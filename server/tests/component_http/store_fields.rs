use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, confirming, release};
use crate::component_http::world::{MIDDLE, TAIL, World};

const CHANGES_NOTES: &str = "[[provides]]\ninterface = \"vendor:chain/tail\"\nchanges = [\"note\"]\n\
    title = { en = \"Read and change notes\" }\ntext = { en = \"Sees and changes the notes\" }\n";
const HIDES_NOTES: &str = "[[provides]]\ninterface = \"vendor:chain/tail\"\nreads = [\"other\"]\n\
    title = { en = \"Read notes\" }\ntext = { en = \"Sees the notes\" }\n";
const PERSONAL_NOTES: &str = "[[provides]]\ninterface = \"vendor:chain/tail\"\nreads = [\"note\"]\n\
    personal = true\ntitle = { en = \"Read notes\" }\ntext = { en = \"Sees the notes\" }\n";
const NOTED: &str = "[[events]]\ninterface = \"vendor:chain/tail\"\nname = \"note.written\"\n\
    subject = \"note\"\ntext = { en = \"Learn when a note is written\" }\n";
const HEARS_NOTED: &str =
    "[[subscriptions]]\nsource = \"vendor:chain/tail\"\nname = \"note.written\"\n";

fn tail(version: &'static str, sections: &'static str) -> Release {
    Release {
        sections,
        ..release(TAIL, version, Fixture::Tail)
    }
}

async fn stocked(releases: &[Release]) -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(releases);
    world.subscribe(&shelf).await;
    (world, shelf)
}

fn only<'a>(offer: &'a Value, list: &str) -> &'a Value {
    let found = offer[list].as_array().expect("a list");
    assert_eq!(found.len(), 1, "{offer}");
    &found[0]
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_is_shown_with_the_words_of_its_provider() {
    let (world, _shelf) =
        stocked(&[tail("1.0.0", ""), release(MIDDLE, "1.0.0", Fixture::Middle)]).await;
    world.take_offer(TAIL).await;

    let offer = world.offer(MIDDLE).await;

    let shown = only(&offer, "connections");
    assert_eq!(shown["title"], "Read notes");
    assert_eq!(
        shown["hint"],
        format!("From App {TAIL}: Sees the notes of the tail")
    );
    assert_eq!(shown["isChanging"], false);
    assert_eq!(shown["isPersonal"], false);
    assert_eq!(offer["isSendingPersonalData"], false);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_function_the_manifest_does_not_list_is_refused() {
    let (world, _shelf) = stocked(&[tail("1.0.0", HIDES_NOTES)]).await;

    let offer = world.offer(TAIL).await;

    let blocked = offer["blocked"].as_str().expect("a reason");
    assert!(blocked.contains("vendor:chain/tail#note"), "{blocked}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_provider_that_starts_to_change_things_is_asked_about_again() {
    let (world, shelf) =
        stocked(&[tail("1.0.0", ""), release(MIDDLE, "1.0.0", Fixture::Middle)]).await;
    world.take_offer(TAIL).await;
    world.take_offer(MIDDLE).await;

    shelf.publish(&[tail("1.1.0", "")]);
    world.sync().await;
    let same = world.offer(TAIL).await;
    assert_eq!(only(&same, "connections")["isNew"], false);
    assert_eq!(same["isAskingForMore"], false, "{same}");

    shelf.publish(&[tail("2.0.0", CHANGES_NOTES)]);
    world.sync().await;
    let more = world.offer(TAIL).await;
    let shown = only(&more, "connections");
    assert_eq!(shown["isNew"], true, "{more}");
    assert_eq!(shown["isChanging"], true);
    assert_eq!(shown["title"], "Read and change notes");
    assert_eq!(more["isAskingForMore"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_that_sees_personal_data_and_reaches_out_is_warned_about() {
    let reaching = Release {
        scopes: r#""acloud:platform/config", "acloud:platform/http-client""#,
        ..release(MIDDLE, "1.0.0", Fixture::Middle)
    };
    let (world, _shelf) = stocked(&[tail("1.0.0", PERSONAL_NOTES), reaching]).await;
    world.take_offer(TAIL).await;

    let offer = world.offer(MIDDLE).await;

    assert_eq!(only(&offer, "connections")["isPersonal"], true, "{offer}");
    assert_eq!(offer["isSendingPersonalData"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_event_of_a_field_is_offered_from_the_connected_app() {
    let hearing = Release {
        sections: HEARS_NOTED,
        ..release(MIDDLE, "1.0.0", Fixture::Middle)
    };
    let (world, _shelf) = stocked(&[tail("1.0.0", NOTED), hearing]).await;
    world.take_offer(TAIL).await;

    let offer = world.offer(MIDDLE).await;

    let shown = only(&offer, "subscriptions");
    assert_eq!(shown["title"], "Learn when a note is written");
    assert_eq!(shown["isAvailable"], true, "{offer}");
    let hint = shown["hint"].as_str().expect("a hint");
    assert!(hint.ends_with(&format!("App {TAIL}")), "{hint}");
    let request = confirming(&offer);
    assert_eq!(
        request["subscriptions"][0]["source"],
        json!("vendor:chain/tail")
    );
    let (status, body) = world.take(MIDDLE, request).await;
    assert_eq!(status, 302, "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_with_a_badge_is_installed() {
    let (world, _shelf) = stocked(&[release(TAIL, "1.0.0", Fixture::Badge)]).await;

    let offer = world.offer(TAIL).await;

    assert!(offer["blocked"].is_null(), "{offer}");
    world.take_offer(TAIL).await;
}
