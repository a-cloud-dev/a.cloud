use std::time::{Duration, Instant};

use acloud_core::capabilities::{Filter, Invocation, Principal};
use acloud_core::collections::{Action, Kind, Op};
use acloud_core::files::Condition;

use crate::harness::{Env, NOTES, SCOPE};

const RUNS: usize = 20;
const MONTH: (i64, i64) = (1_772_323_200, 1_775_001_600);

fn put(collection: &str, uri: String, data: String) -> Op {
    Op {
        calendar: collection.to_owned(),
        uri,
        action: Action::Put {
            data,
            condition: Condition::None,
        },
    }
}

fn card(at: usize) -> Op {
    let data = format!(
        "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:c{at}\r\nFN:Person {:05}\r\nCATEGORIES:group{}\r\nEMAIL:person{at}@example.org\r\nTEL:+49 30 {at:07}\r\nORG:Example {}\r\nEND:VCARD\r\n",
        (at * 7919) % 10_000,
        at % 12,
        at % 90
    );
    put("contacts", format!("c{at}.vcf"), data)
}

fn event(at: usize) -> Op {
    let rule = if at.is_multiple_of(10) {
        "RRULE:FREQ=WEEKLY\r\n"
    } else {
        ""
    };
    let day = 1 + at % 28;
    let month = 1 + at % 12;
    let data = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:e{at}\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:2026{month:02}{day:02}T090000Z\r\nDTEND:2026{month:02}{day:02}T100000Z\r\n{rule}SUMMARY:Event {at}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    );
    put("personal", format!("e{at}.ics"), data)
}

async fn seed(env: &Env, kind: Kind, count: usize, make: fn(usize) -> Op) {
    env.cloud.collections.list(env.ada, kind).await.unwrap();
    let all: Vec<Op> = (0..count).map(make).collect();
    for chunk in all.chunks(500) {
        env.cloud
            .collections
            .deliver(env.ada, kind, chunk)
            .await
            .unwrap();
    }
}

fn report(what: &str, mut times: Vec<Duration>) {
    times.sort();
    let at = |share: usize| times[(times.len() - 1) * share / 100];
    println!("{what}: median {:?}, worst {:?}", at(50), at(100));
}

fn person(env: &Env) -> Invocation {
    Invocation {
        scope: SCOPE.into(),
        generation: env.generation,
        tenant: "main".into(),
        plugin: NOTES.into(),
        digest: String::new(),
        principal: Principal::User(env.ada),
    }
}

async fn timed_entries(env: &Env, book: &[String], text: Option<&str>) -> (Vec<Duration>, u32) {
    let filter = Filter {
        text: text.map(str::to_owned),
        category: None,
    };
    let mut times = Vec::new();
    let mut total = 0;
    for _ in 0..RUNS {
        let started = Instant::now();
        let page = env
            .capabilities
            .entries(&person(env), book, &filter, None, 100)
            .await
            .unwrap();
        times.push(started.elapsed());
        total = page.total;
    }
    (times, total)
}

async fn whole_list(env: &Env, book: &[String]) -> (Duration, usize, usize) {
    let started = Instant::now();
    let (mut after, mut seen, mut calls): (Option<String>, usize, usize) = (None, 0, 0);
    loop {
        let page = env
            .capabilities
            .entries(
                &person(env),
                book,
                &Filter::default(),
                after.as_deref(),
                2_000,
            )
            .await
            .unwrap();
        seen += page.items.len();
        calls += 1;
        after = page.next;
        if after.is_none() {
            return (started.elapsed(), seen, calls);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement, run by hand"]
async fn a_list_of_ten_thousand_contacts_and_a_month_of_events() {
    let env = Env::new().await;
    seed(&env, Kind::AddressBook, 10_000, card).await;
    seed(&env, Kind::Calendar, 2_000, event).await;
    let ids = |found: Vec<acloud_core::capabilities::CollectionView>| -> Vec<String> {
        found.into_iter().map(|one| one.id).collect()
    };
    let by = person(&env);
    let book = ids(env
        .capabilities
        .collections(&by, Kind::AddressBook)
        .await
        .unwrap());
    let calendar = ids(env
        .capabilities
        .collections(&by, Kind::Calendar)
        .await
        .unwrap());

    for text in [None, Some("person 004"), Some("person1234@"), Some("zz")] {
        let (times, total) = timed_entries(&env, &book, text).await;
        report(&format!("first 100 of {total}, text {text:?}"), times);
    }
    let (took, seen, calls) = whole_list(&env, &book).await;
    println!("all {seen} entries in {calls} calls: {took:?}");

    let mut times = Vec::new();
    let (mut objects, mut occurrences, mut calls) = (0, 0, 0);
    for _ in 0..RUNS {
        let started = Instant::now();
        let mut after: Option<String> = None;
        (objects, occurrences, calls) = (0, 0, 0);
        loop {
            let span = env
                .capabilities
                .between(&by, &calendar, MONTH, after.as_deref())
                .await
                .unwrap();
            objects += span.objects.len();
            occurrences += span.occurrences.len();
            calls += 1;
            after = span.next;
            if after.is_none() {
                break;
            }
        }
        times.push(started.elapsed());
    }
    report(
        &format!("month: {objects} objects, {occurrences} occurrences in {calls} calls"),
        times,
    );
}
