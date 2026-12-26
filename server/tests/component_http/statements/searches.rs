use super::{Counted, PLUGIN, bounds};

#[tokio::test(flavor = "multi_thread")]
async fn a_search_in_one_app_and_over_everything_stays_within_its_statements() {
    let counted = Counted::with_the_app().await;
    counted.seed().await;
    let json = [("accept", "application/json")];
    let path = format!("/apps/{PLUGIN}/find/needle");

    let one = counted.call(&path, "20").await;
    let full = "/search/full?q=needle&longer=true";
    let full = counted.count(full, &json, "needle 1").await;
    let instant = "/search/instant?q=needle&longer=true";
    let instant = counted.count(instant, &json, "needle 1").await;

    one.within(&bounds(&[
        ("grants", 1),
        ("other", 10),
        ("person", 22),
        ("ping", 35),
        ("rules", 2),
        ("session", 1),
    ]));
    full.within(&bounds(&[
        ("other", 8),
        ("person", 24),
        ("ping", 34),
        ("rules", 2),
        ("session", 1),
    ]));
    instant.within(&bounds(&[
        ("other", 6),
        ("person", 24),
        ("ping", 32),
        ("rules", 2),
        ("session", 1),
    ]));
}

#[tokio::test(flavor = "multi_thread")]
async fn writing_many_entries_stays_within_its_statements() {
    let counted = Counted::with_the_app().await;
    counted.seed().await;
    let path = format!("/apps/{PLUGIN}/many");

    let written = counted.call(&path, "50").await;

    written.within(&bounds(&[
        ("grants", 53),
        ("other", 61),
        ("own", 1),
        ("person", 1),
        ("ping", 118),
        ("schema", 2),
        ("session", 1),
        ("transaction", 2),
    ]));
}
