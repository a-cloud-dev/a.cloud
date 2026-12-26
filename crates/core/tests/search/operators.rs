use acloud_core::files::Permissions;
use acloud_search::testing::plain_text;
use acloud_search::{Kind, Mode};
use sqlx::PgPool;

use crate::kit::*;

const NOW: i64 = 1_781_000_000;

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
        let plain_text = plain_text(&format!("bericht {extra}"), NOW);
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
    assert!(hits(&find(&w, bob, "plan typ:person").await).is_empty());
    assert!(hits(&find(&w, bob, "plan von:niemand").await).is_empty());
    let mut ask = asked("plan", Mode::Full);
    ask.kinds = vec![Kind::Person];
    assert!(hits(&answered(&w, bob, &ask).await).is_empty());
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
