use std::time::{Duration, Instant};

use acloud_core::capabilities::{Filter, Invocation, Key, Operation, Principal};

use crate::harness::{Env, NOTES, SCOPE};

const RUNS: usize = 20;

fn card(at: usize) -> String {
    format!(
        "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:c{at}\r\nFN:Person {:05}\r\nCATEGORIES:group{}\r\nEMAIL:person{at}@example.org\r\nTEL:+49 30 {at:07}\r\nORG:Example {}\r\nEND:VCARD\r\n",
        (at * 7919) % 10_000,
        at % 12,
        at % 90
    )
}

async fn seed(env: &Env, book: &str, count: usize) {
    let all: Vec<Operation> = (0..count)
        .map(|at| Operation::Put {
            key: Key {
                collection: book.to_owned(),
                uid: format!("c{at}"),
            },
            data: card(at),
            etag: None,
        })
        .collect();
    for chunk in all.chunks(200) {
        env.capabilities
            .apply_operations(&person(env), chunk)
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
async fn a_list_of_ten_thousand_contacts() {
    let env = Env::new().await;
    let found = env.capabilities.collections(&person(&env)).await.unwrap();
    let book = [found[0].id.clone()];
    seed(&env, &book[0], 10_000).await;

    for text in [None, Some("person 004"), Some("person1234@"), Some("zz")] {
        let (times, total) = timed_entries(&env, &book, text).await;
        report(&format!("first 100 of {total}, text {text:?}"), times);
    }
    let (took, seen, calls) = whole_list(&env, &book).await;
    println!("all {seen} entries in {calls} calls: {took:?}");
}
