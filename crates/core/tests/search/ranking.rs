use std::time::Duration;

use acloud_core::search::{Kind, Mode, Patience};
use sqlx::PgPool;

use crate::kit::*;

async fn corpus(db: PgPool) -> (World, i64) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    for (title, body) in [
        (
            "Rechnungen 2026",
            "Die Rechnung wird monatlich an die Kunden verschickt und archiviert.",
        ),
        (
            "Reisekosten",
            "Eine Rechnung für Hotel und Bahn muss mit dem Beleg eingereicht werden.",
        ),
        (
            "Urlaubsplanung",
            "Der Urlaub wird im Kalender eingetragen und von der Leitung genehmigt.",
        ),
        (
            "Running guide",
            "The team runs the weekly build and the builds are checked on Monday.",
        ),
        (
            "Deployment notes",
            "We deploy every Friday. Deployments are announced in the channel.",
        ),
        (
            "Müller Protokoll",
            "Das Treffen mit Herrn Müller war produktiv.",
        ),
    ] {
        page(&w, alice, title, body).await;
    }
    index(&w).await;
    (w, alice)
}

#[sqlx::test]
async fn german_words_match_by_stem_and_titles_rank_first(db: PgPool) {
    let (w, alice) = corpus(db).await;
    let found = titles(&find(&w, alice, "Rechnung").await);
    assert_eq!(found.first().map(String::as_str), Some("Rechnungen 2026"));
    assert!(found.contains(&"Reisekosten".to_owned()));
    assert!(!found.contains(&"Urlaubsplanung".to_owned()));
    let found = titles(&find(&w, alice, "Urlaube Kalender").await);
    assert_eq!(found, ["Urlaubsplanung"]);
}

#[sqlx::test]
async fn english_words_match_by_stem(db: PgPool) {
    let (w, alice) = corpus(db).await;
    assert_eq!(
        titles(&find(&w, alice, "running builds").await),
        ["Running guide"]
    );
    assert_eq!(
        titles(&find(&w, alice, "deploying").await),
        ["Deployment notes"]
    );
}

#[sqlx::test]
async fn accents_are_ignored_in_both_directions(db: PgPool) {
    let (w, alice) = corpus(db).await;
    assert_eq!(
        titles(&find(&w, alice, "Muller").await),
        ["Müller Protokoll"]
    );
    assert_eq!(
        titles(&find(&w, alice, "müller").await),
        ["Müller Protokoll"]
    );
}

#[sqlx::test]
async fn instant_mode_finds_prefixes_substrings_and_typos_from_titles(db: PgPool) {
    let (w, alice) = corpus(db).await;
    assert_eq!(
        titles(&instant(&w, alice, "rechn").await),
        ["Rechnungen 2026"]
    );
    assert_eq!(
        titles(&instant(&w, alice, "isekost").await),
        ["Reisekosten"]
    );
    assert_eq!(
        titles(&instant(&w, alice, "Reisekotsen").await),
        ["Reisekosten"]
    );
}

#[sqlx::test]
async fn a_slow_search_says_it_is_incomplete_and_a_longer_one_finds_the_rest(db: PgPool) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    page(&w, alice, "Budget", "figures").await;
    index(&w).await;
    let mut busy = w.db.begin().await.unwrap();
    sqlx::query("LOCK TABLE search_doc IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *busy)
        .await
        .unwrap();
    let mut usual = request(alice, "budget", Mode::Full);
    usual.patience = Patience::Usual;

    let hurried = w.cloud.search.search(&usual).await.unwrap();
    let release = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(1)).await;
        busy.commit().await
    });
    let patient = find(&w, alice, "budget").await;

    release.await.unwrap().unwrap();
    assert!(hits(&hurried).is_empty());
    assert!(hurried.late.contains(&Kind::File));
    assert_eq!(titles(&patient), ["Budget"]);
    assert!(patient.late.is_empty());
}

#[sqlx::test]
async fn instant_mode_never_reads_bodies(db: PgPool) {
    let (w, alice) = corpus(db).await;
    assert!(hits(&instant(&w, alice, "archiviert").await).is_empty());
    assert!(!hits(&find(&w, alice, "archiviert").await).is_empty());
}

#[sqlx::test]
async fn snippets_mark_the_matched_words(db: PgPool) {
    let (w, alice) = corpus(db).await;
    let answer = find(&w, alice, "archiviert").await;
    let snippet = hits(&answer)[0].snippet.clone().unwrap();
    let marked: String = snippet
        .text
        .chars()
        .skip(snippet.marks[0].0)
        .take(snippet.marks[0].1 - snippet.marks[0].0)
        .collect();
    assert_eq!(marked.to_lowercase(), "archiviert");
}

#[sqlx::test]
async fn phrases_and_negations_narrow_the_result(db: PgPool) {
    let (w, alice) = corpus(db).await;
    assert_eq!(
        titles(&find(&w, alice, "\"Hotel und Bahn\"").await),
        ["Reisekosten"]
    );
    assert!(hits(&find(&w, alice, "\"Bahn und Hotel\"").await).is_empty());
    let both = titles(&find(&w, alice, "Rechnung").await);
    let minus = titles(&find(&w, alice, "Rechnung -Hotel").await);
    assert!(both.len() > minus.len());
    assert!(!minus.contains(&"Reisekosten".to_owned()));
}

#[sqlx::test]
async fn paging_returns_every_hit_exactly_once(db: PgPool) {
    let (w, alice) = corpus(db).await;
    let mut seen = Vec::new();
    let mut offset = 0;
    loop {
        let mut request = request(alice, "Die", Mode::Full);
        request.limit = 2;
        request.offset = offset;
        let answer = w.cloud.search.search(&request).await.unwrap();
        seen.extend(titles(&answer));
        match answer.next_offset {
            Some(next) => offset = next,
            None => break,
        }
    }
    let mut unique = seen.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(seen.len(), unique.len());
}
