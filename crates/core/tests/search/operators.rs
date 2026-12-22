use acloud_core::files::Permissions;
use acloud_core::search::operators::parse;
use acloud_core::search::{Kind, Mode};
use sqlx::PgPool;

use crate::kit::*;

const NOW: i64 = 1_781_000_000;

#[test]
fn recognised_operators_become_chips_and_leave_the_text() {
    let parsed = parse("von:anna typ:kontakt \"exakte phrase\" -spam rechnung", NOW);
    assert_eq!(parsed.people, ["anna"]);
    assert_eq!(parsed.kinds, [Kind::Contact]);
    assert_eq!(parsed.text, "\"exakte phrase\" -spam rechnung");
    assert_eq!(parsed.chips.len(), 2);
}

#[test]
fn unknown_operators_and_bad_values_stay_plain_text() {
    let parsed = parse(
        "foo:bar typ:unsinn vor:gestern-nicht https://example.org",
        NOW,
    );
    assert!(parsed.chips.is_empty());
    assert!(parsed.text.contains("foo:bar") && parsed.text.contains("https://example.org"));
}

#[test]
fn german_and_english_date_words_give_the_same_range() {
    for (german, english) in [
        ("heute", "today"),
        ("gestern", "yesterday"),
        ("diese woche", "this week"),
        ("letzte woche", "last week"),
        ("letzten monat", "last month"),
    ] {
        let a = parse(&format!("bericht {german}"), NOW);
        let b = parse(&format!("bericht {english}"), NOW);
        assert_eq!((a.after, a.before), (b.after, b.before), "{german}");
        assert!(a.after.is_some() && a.before.is_some());
        assert_eq!(a.text, "bericht");
    }
    let week = parse("letzte woche", NOW);
    assert_eq!(week.before.unwrap() - week.after.unwrap(), 7 * 86_400);
}

#[test]
fn explicit_dates_give_day_boundaries() {
    let on = parse("am:2026-03-10", NOW);
    assert_eq!(on.before.unwrap() - on.after.unwrap(), 86_400);
    let range = parse("nach:2026-03-01 vor:2026-03-20", NOW);
    assert!(range.after.unwrap() < range.before.unwrap());
}

fn noise(seed: u64) -> String {
    let parts = [
        "von:",
        "typ:",
        "in:",
        "vor:",
        "nach:",
        "am:",
        "an:",
        "-",
        "\"",
        " ",
        "heute",
        "x",
        "2026-01-01",
        "ticket",
        "anna",
        ":",
        "%",
        "_",
        "letzte woche",
    ];
    let mut state = seed;
    let mut out = String::new();
    for _ in 0..8 {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        out.push_str(parts[usize::try_from(state >> 33).unwrap() % parts.len()]);
    }
    out
}

#[sqlx::test]
async fn operators_only_narrow_never_widen(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "anna").await;
    let bob = user(&w, "bob").await;
    let root = root_id(&w, alice).await;
    page(&w, alice, "Bericht Alpha", "bericht alpha inhalt").await;
    page(&w, bob, "Bericht Beta", "bericht beta inhalt").await;
    file(&w, alice, root, "bericht.txt", "bericht datei").await;
    index(&w).await;
    let base = find(&w, alice, "bericht").await;
    let base_titles = titles(&base);
    assert!(base_titles.len() >= 2);
    for seed in 0..60 {
        let extra = noise(seed);
        let widened = titles(&find(&w, alice, &format!("bericht {extra}")).await);
        let plain_text = parse(&format!("bericht {extra}"), NOW).text;
        let baseline = titles(&find(&w, alice, &plain_text).await);
        assert!(
            widened.iter().all(|title| baseline.contains(title)),
            "{extra:?}: {widened:?} not within {baseline:?}"
        );
    }
}

#[sqlx::test]
async fn von_and_typ_select_by_author_and_kind(db: PgPool) {
    let w = world(db);
    let anna = user(&w, "anna").await;
    let bob = user(&w, "bob").await;
    let annas = page(&w, anna, "Plan von Anna", "gemeinsamer plan").await;
    share_with(&w, anna, annas, bob, Permissions::READ).await;
    page(&w, bob, "Plan von Bob", "gemeinsamer plan").await;
    let root = root_id(&w, anna).await;
    file(&w, anna, root, "plan.txt", "gemeinsamer plan").await;
    index(&w).await;
    assert_eq!(
        find(&w, bob, "plan")
            .await
            .groups
            .iter()
            .map(|g| g.hits.len())
            .sum::<usize>(),
        2
    );
    assert_eq!(
        titles(&find(&w, bob, "plan von:anna").await),
        ["Plan von Anna"]
    );
    assert_eq!(
        titles(&find(&w, bob, "plan von:bob").await),
        ["Plan von Bob"]
    );
    assert_eq!(
        titles(&find(&w, bob, "plan typ:datei von:bob").await),
        ["Plan von Bob"]
    );
    assert!(hits(&find(&w, bob, "plan typ:kontakt").await).is_empty());
    assert!(hits(&find(&w, bob, "plan von:niemand").await).is_empty());
    let mut ask = request(bob, "plan", Mode::Full);
    ask.kinds = vec![Kind::Contact];
    assert!(hits(&w.cloud.search.search(&ask).await.unwrap()).is_empty());
}

#[sqlx::test]
async fn filter_only_queries_browse_by_recency(db: PgPool) {
    let w = world(db);
    let anna = user(&w, "anna").await;
    page(&w, anna, "Heutige Notiz", "text").await;
    index(&w).await;
    assert!(titles(&find(&w, anna, "typ:datei heute").await).contains(&"Heutige Notiz".to_owned()));
    assert!(hits(&find(&w, anna, "typ:datei gestern").await).is_empty());
}
