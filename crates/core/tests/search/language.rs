use sqlx::PgPool;

use crate::kit::*;

async fn corpus(db: PgPool) -> (World, i64) {
    let w = world(db);
    let alice = user(&w, "alice").await;
    for (title, body) in [
        (
            "Hausordnung",
            "Die Häuser der Siedlung haben gemeinsame Regeln für Gäste und Kinder.",
        ),
        (
            "Wegbeschreibung",
            "Die Straße führt am Bahnhof vorbei, die Läufer laufen jeden Morgen.",
        ),
        (
            "Rechnungsnummer",
            "Jede Rechnungsnummer wird vergeben, bevor Zahlungen gebucht werden.",
        ),
        (
            "Release notes",
            "The services were restarted and the databases are migrated while users keep working.",
        ),
        (
            "Mitarbeiter",
            "Die Mitarbeiterin plant den Urlaub der Mitarbeiter für das nächste Jahr.",
        ),
    ] {
        page(&w, alice, title, body).await;
    }
    index(&w).await;
    (w, alice)
}

#[sqlx::test]
async fn german_stemming_folds_plurals_umlauts_and_verb_forms(db: PgPool) {
    let (w, alice) = corpus(db).await;
    assert_eq!(titles(&find(&w, alice, "Haus").await), ["Hausordnung"]);
    assert_eq!(titles(&find(&w, alice, "Gast").await), ["Hausordnung"]);
    assert_eq!(titles(&find(&w, alice, "Kind").await), ["Hausordnung"]);
    assert_eq!(
        titles(&find(&w, alice, "Strasse").await),
        ["Wegbeschreibung"]
    );
    assert_eq!(
        titles(&find(&w, alice, "Straße").await),
        ["Wegbeschreibung"]
    );
    assert_eq!(
        titles(&find(&w, alice, "Läufer").await),
        ["Wegbeschreibung"]
    );
    assert_eq!(
        titles(&find(&w, alice, "Mitarbeiter").await)
            .first()
            .map(String::as_str),
        Some("Mitarbeiter")
    );
    assert!(titles(&find(&w, alice, "Mitarbeiterin").await).contains(&"Mitarbeiter".to_owned()));
}

#[sqlx::test]
async fn english_stemming_folds_plurals_and_endings(db: PgPool) {
    let (w, alice) = corpus(db).await;
    assert_eq!(
        titles(&find(&w, alice, "service restart").await),
        ["Release notes"]
    );
    assert_eq!(
        titles(&find(&w, alice, "database migration").await),
        ["Release notes"]
    );
    assert_eq!(
        titles(&find(&w, alice, "user working").await),
        ["Release notes"]
    );
}

#[sqlx::test]
async fn german_compounds_are_found_through_the_title_lane_not_by_splitting(db: PgPool) {
    let (w, alice) = corpus(db).await;
    assert_eq!(
        titles(&instant(&w, alice, "nummer").await),
        ["Rechnungsnummer"]
    );
    assert_eq!(
        titles(&instant(&w, alice, "rechnungsn").await),
        ["Rechnungsnummer"]
    );
    assert!(hits(&find(&w, alice, "Zahlung").await).len() == 1);
}

#[sqlx::test]
async fn typos_in_titles_are_tolerated_for_a_missing_extra_and_swapped_letter(db: PgPool) {
    let (w, alice) = corpus(db).await;
    for typo in [
        "Hausordnug",
        "Hausordnnung",
        "Hausrodnung",
        "Wegbeschreibnug",
        "Mitarbieter",
    ] {
        let found = titles(&instant(&w, alice, typo).await);
        assert_eq!(found.len(), 1, "{typo}: {found:?}");
    }
    assert!(hits(&instant(&w, alice, "Quarkspeise").await).is_empty());
}

#[sqlx::test]
async fn very_short_queries_stay_exact_and_cheap(db: PgPool) {
    let (w, alice) = corpus(db).await;
    let found = titles(&instant(&w, alice, "mit").await);
    assert!(
        found
            .iter()
            .all(|title| title.to_lowercase().contains("mit")),
        "{found:?}"
    );
}
