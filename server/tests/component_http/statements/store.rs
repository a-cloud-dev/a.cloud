use super::kinds::Counts;
use super::{Counted, PLUGIN, bounds, measured, release};
use crate::component_http::fixtures::Fixture;
use crate::component_http::world::{FRONT, MIDDLE, TAIL, package};

async fn with_four_sources() -> Counted {
    let counted = Counted::with_the_app().await;
    for (id, fixture) in [
        (TAIL, Fixture::Tail),
        (MIDDLE, Fixture::Middle),
        (FRONT, Fixture::Front),
    ] {
        let package = package(id, "1.0.0", fixture, "", &[]);
        counted.world.listed(id, "1.0.0", &package).await;
    }
    counted
}

async fn opened(path: &str) -> Counts {
    let counted = with_four_sources().await;
    counted
        .count_for(&counted.world.admin, path, (&[], PLUGIN))
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn the_front_of_the_store_stays_within_its_statements() {
    let front = opened("/store").await;

    front.within(&bounds(&[
        ("other", 10),
        ("person", 3),
        ("ping", 11),
        ("session", 2),
    ]));
}

#[tokio::test(flavor = "multi_thread")]
async fn one_app_in_the_store_stays_within_its_statements() {
    let app = opened(&format!("/store/apps/{PLUGIN}")).await;

    app.within(&bounds(&[
        ("other", 10),
        ("person", 3),
        ("ping", 11),
        ("session", 2),
    ]));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_new_app_would_get_stays_within_its_statements() {
    let counted = Counted::with_the_app().await;
    let shelf = counted.shelf.as_ref().expect("the shelf of the app");
    shelf.publish(&[measured(), release(TAIL, "1.0.0", Fixture::Tail)]);
    counted.world.sync().await;
    let path = format!("/store/apps/{TAIL}?install=true");

    let offer = counted
        .count_for(&counted.world.admin, &path, (&[], TAIL))
        .await;

    offer.within(&bounds(&[
        ("other", 43),
        ("person", 6),
        ("ping", 13),
        ("session", 2),
        ("transaction", 4),
    ]));
}

#[tokio::test(flavor = "multi_thread")]
async fn one_app_under_administration_stays_within_its_statements() {
    let app = opened(&format!("/admin/apps/{PLUGIN}")).await;

    app.within(&bounds(&[
        ("other", 25),
        ("person", 3),
        ("ping", 16),
        ("session", 2),
        ("transaction", 2),
    ]));
}
