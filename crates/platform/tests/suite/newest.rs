use std::io::Write;
use std::time::{Duration, Instant};

use acloud_core::testing::plugin_fill::fill_findable;

use crate::finding::keep_out;
use crate::harness::{Env, NOTES, OTHER};
use crate::search::index;

const TAKEN_IN_AT_ONCE: usize = 100;

pub type Entry = (String, &'static str, String);

struct Page {
    ids: Vec<String>,
    next: Option<String>,
}

fn page(answer: &str) -> Page {
    let answer = answer.strip_prefix("ok:").expect(answer);
    let (hits, next) = answer.split_once('|').expect(answer);
    let of = |hit: &str| hit.split(' ').next().unwrap_or_default().to_owned();
    Page {
        ids: hits
            .split(';')
            .filter(|hit| !hit.is_empty())
            .map(of)
            .collect(),
        next: Some(next.to_owned()).filter(|next| !next.is_empty()),
    }
}

pub async fn asked(env: &Env, user: i64, step: &[&str]) -> String {
    env.run(NOTES, user, "main", &[step]).await.remove(0)
}

pub async fn put(env: &Env, entries: &[Entry], second: impl Fn(usize) -> i64) {
    let seconds: Vec<String> = (0..entries.len())
        .map(|at| second(at).to_string())
        .collect();
    let steps: Vec<[&str; 5]> = entries
        .iter()
        .zip(&seconds)
        .map(|((id, page, title), second)| ["index-at", second, id, *page, title])
        .collect();
    for part in steps.chunks(TAKEN_IN_AT_ONCE) {
        let part: Vec<&[&str]> = part.iter().map(<[_; 5]>::as_slice).collect();
        env.notes(&part).await;
        index(env).await;
    }
}

pub async fn pages(env: &Env, names: &[&str]) {
    for name in names {
        env.notes(&[&["register", "page", name]]).await;
    }
}

async fn all(env: &Env, user: i64, query: &str, limit: &str) -> Vec<String> {
    let (mut found, mut after) = (Vec::new(), String::new());
    for _ in 0..100 {
        let answer = asked(env, user, &["newest", query, &after, limit]).await;
        let page = page(&answer);
        found.extend(page.ids);
        match page.next {
            Some(next) => after = next,
            None => return found,
        }
    }
    panic!("the search never ends");
}

pub fn named(range: std::ops::Range<usize>, page: &'static str) -> Vec<Entry> {
    range
        .map(|at| (format!("e{at:04}"), page, format!("Hangar {at}")))
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn all_hits_come_page_by_page_with_the_last_changed_first() {
    let env = Env::new().await;
    pages(&env, &["p1"]).await;
    put(&env, &named(0..130, "p1"), |at| 1_000 + at as i64 / 10).await;

    let found = all(&env, env.ada, "hangar", "7").await;

    let wanted: Vec<String> = (0..130).rev().map(|at| format!("e{at:04}")).collect();
    assert_eq!(found, wanted);
    let first = asked(&env, env.ada, &["newest", "hangar 129", "", "7"]).await;
    let shown = "ok:e0129 Hangar 129 [Hangar 129 body] 1012|";
    assert_eq!(first, shown);
    let most = asked(&env, env.ada, &["newest", "body", "", "5000"]).await;
    assert_eq!(page(&most).ids.len(), 100);
}

#[tokio::test(flavor = "multi_thread")]
async fn entries_that_come_meanwhile_neither_repeat_nor_drop_a_hit() {
    let env = Env::new().await;
    pages(&env, &["p1"]).await;
    put(&env, &named(0..6, "p1"), |at| 1_000 + at as i64).await;
    let first = page(&asked(&env, env.ada, &["newest", "hangar", "", "3"]).await);
    assert_eq!(first.ids, ["e0005", "e0004", "e0003"]);

    put(&env, &named(6..9, "p1"), |at| 2_000 + at as i64).await;
    env.notes(&[&["unindex", "e0003"]]).await;
    index(&env).await;

    let after = first.next.expect("there is more");
    let second = page(&asked(&env, env.ada, &["newest", "hangar", &after, "3"]).await);
    assert_eq!(second.ids, ["e0002", "e0001", "e0000"]);
    assert_eq!(second.next, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_holds_only_what_the_person_may_see_and_what_was_asked_about() {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    pages(&env, &["p1", "p2", "p3"]).await;
    for (range, about) in [(0..20, "p1"), (20..40, "p2"), (40..60, "p3")] {
        let start = range.start as i64;
        put(&env, &named(range, about), |at| 1_000 + start + at as i64).await;
    }
    let all_of_bob = || all(&env, env.bob, "hangar", "4");
    assert!(all_of_bob().await.is_empty());

    env.notes(&[
        &["grant", "page", "p1", &bob, "read"],
        &["grant", "page", "p3", &bob, "read"],
    ])
    .await;
    assert_eq!(all_of_bob().await.len(), 40);
    keep_out(&env, "p3").await;

    let wanted: Vec<String> = (0..20).rev().map(|at| format!("e{at:04}")).collect();
    assert_eq!(all_of_bob().await, wanted);
    let about = asked(&env, env.ada, &["newest", "hangar", "", "100", "p2"]).await;
    let about = page(&about);
    assert_eq!((about.ids.len(), about.next), (20, None));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_next_is_good_only_for_its_own_search() {
    let env = Env::new().await;
    pages(&env, &["p1"]).await;
    put(&env, &named(0..5, "p1"), |at| 1_000 + at as i64).await;
    let first = page(&asked(&env, env.ada, &["newest", "hangar", "", "2"]).await);
    let next = first.next.expect("there is more");
    let is_refused = |answer: String| {
        assert!(answer.contains("invalid"), "{answer}");
        assert!(answer.contains("not the `next`"), "{answer}");
    };

    let again = page(&asked(&env, env.ada, &["newest", "hangar", &next, "9"]).await);
    assert_eq!(again.ids.len(), 3);
    is_refused(asked(&env, env.ada, &["newest", "body", &next, "2"]).await);
    is_refused(asked(&env, env.ada, &["newest", "hangar", &next, "2", "p1"]).await);
    is_refused(asked(&env, env.bob, &["newest", "hangar", &next, "2"]).await);
    let other = env
        .run(OTHER, env.ada, "main", &[&["newest", "hangar", &next, "2"]])
        .await;
    is_refused(other[0].clone());
    for broken in ["e0003", "test:}{", "\u{1F6A9}", &next[..next.len() - 1]] {
        is_refused(asked(&env, env.ada, &["newest", "hangar", broken, "2"]).await);
    }
}

const TURNS: usize = 15;

async fn timed(env: &Env, user: i64, step: &[&str]) -> (Duration, String) {
    let mut took = Vec::new();
    let mut answer = String::new();
    for _ in 0..TURNS {
        let started = Instant::now();
        answer = asked(env, user, step).await;
        took.push(started.elapsed());
    }
    took.sort_unstable();
    (took[TURNS / 2], answer)
}

async fn measured(env: &Env, count: i32) {
    for (who, user) in [("most", env.ada), ("one in 100", env.bob)] {
        for query in ["spring", "harbour", "otter"] {
            let mut lines = Vec::new();
            let (best, _) = timed(env, user, &["seek", query, "50"]).await;
            let mut after = String::new();
            for number in 1..=10 {
                let step = ["newest", query, &after, "50"];
                let (took, answer) = if number == 1 || number == 10 {
                    timed(env, user, &step).await
                } else {
                    (Duration::ZERO, asked(env, user, &step).await)
                };
                let page = page(&answer);
                if took > Duration::ZERO {
                    lines.push(format!(
                        "page {number}: {took:.1?}, {} hits",
                        page.ids.len()
                    ));
                }
                let Some(next) = page.next else { break };
                after = next;
            }
            let line = format!(
                "{count} entries, sees {who}, {query}: find {best:.1?}; newest {}\n",
                lines.join("; ")
            );
            std::io::stdout().write_all(line.as_bytes()).unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement, run on request on a quiet machine"]
async fn pages_of_many_entries() {
    for count in [5_000, 50_000] {
        let env = Env::new().await;
        fill_findable(&env.cloud.db, NOTES, (env.ada, env.bob), count)
            .await
            .unwrap();
        measured(&env, count).await;
    }
}
