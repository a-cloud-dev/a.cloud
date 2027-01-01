use acloud_plugins::{KeyChange, sign_bytes};
use ed25519_dalek::SigningKey;
use serde_json::{Value, json};

use crate::component_http::apps_from_file::{file, opened};
use crate::component_http::fixtures::Fixture;
use crate::component_http::store::stocked;
use crate::component_http::store_world::{REGISTRY, Shelf, confirming, edges, release, wanted};
use crate::component_http::world::World;

const APP: &str = "chain-tail";
const NOT_THE_AUTHOR: &str = "not by the author";
const SKIPPED: &str = "the change of the author's key is not valid";
const A_FORMER_KEY: &str = "a former key";

fn signer(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn key(seed: u8) -> String {
    hex::encode(signer(seed).verifying_key().to_bytes())
}

fn signed(shelf: &Shelf, (app, version): (&str, &str), (named, by): (u8, u8)) {
    let path = format!("/{app}-{version}.acpkg");
    let package = shelf.files.read().expect("files")[&path].clone();
    let author = json!({ "key": key(named), "signature": sign_bytes(&package, &signer(by)) });
    shelf.relist(app, &[("authorSignature", author)]);
}

fn written(shelf: &Shelf, version: &str, by: (u8, u8)) {
    signed(shelf, (APP, version), by);
}

pub fn with_an_author(shelf: &Shelf, app: &str, version: &str) {
    signed(shelf, (app, version), (1, 1));
}

pub async fn asked_about(world: &World, shelf: &Shelf, app: &str) -> Value {
    let (old, new) = (key(1), key(2));
    let change = json!({ "id": app, "from": old, "to": new, "replacedByStore": true });
    shelf.announce(&[("keyChanges", json!([change]))]);
    world.sync().await;
    json!({ "oldKey": old, "newKey": new, "accepts": true })
}

fn put_out(shelf: &Shelf, version: &'static str, author: Option<u8>) {
    let fixture = match version {
        "2.0.0" => Fixture::UpgradedTail,
        _ => Fixture::Tail,
    };
    shelf.publish(&[release(APP, version, fixture)]);
    if let Some(author) = author {
        written(shelf, version, (author, author));
    }
}

fn change(from: u8, to: u8) -> Value {
    let (from_key, to_key) = (key(from), key(to));
    let text = KeyChange::signed_text(APP, &from_key, &to_key);
    let signature = sign_bytes(text.as_bytes(), &signer(from));
    json!({ "id": APP, "from": from_key, "to": to_key, "signature": signature })
}

fn replaced(from: u8, to: u8) -> Value {
    json!({ "id": APP, "from": key(from), "to": key(to), "replacedByStore": true })
}

async fn by_author(author: Option<u8>) -> (World, Shelf) {
    let (world, shelf) = stocked(&[release(APP, "1.0.0", Fixture::Tail)]).await;
    put_out(&shelf, "1.0.0", author);
    world.sync().await;
    world.take_offer(APP).await;
    (world, shelf)
}

fn wanting(shelf: &Shelf, version: &str) -> Value {
    let mut wanted = file(shelf, version);
    wanted["apps"] = json!({ APP: {
        "version": version, "permissions": ["config"], "source": REGISTRY,
    } });
    wanted
}

async fn managed(world: &World) -> Value {
    let path = format!("/admin/apps/{APP}");
    world.page(&path, "admin/App", "app").await
}

async fn assert_blocked(world: &World, said: &str) {
    world.sync().await;
    let offer = world.offer(APP).await;
    let blocked = offer["blocked"].as_str().unwrap_or_default();
    assert!(blocked.contains(said), "{offer}");
    let (status, body) = world.take(APP, confirming(&offer)).await;
    assert_ne!(status, 302, "{body}");
}

async fn answered(world: &World, (old, new): (u8, u8), accepts: bool) -> u16 {
    let path = format!("/admin/apps/{APP}/author");
    let answer = json!({ "oldKey": key(old), "newKey": key(new), "accepts": accepts });
    world.admin_send("POST", &path, answer).await.0
}

#[tokio::test]
async fn only_the_author_of_the_installed_app_updates_it() {
    let (world, shelf) = by_author(Some(1)).await;

    for author in [None, Some(2)] {
        put_out(&shelf, "2.0.0", author);
        assert_blocked(&world, NOT_THE_AUTHOR).await;
        assert_eq!(managed(&world).await["installedVersion"], "1.0.0");
    }
    let offer = world.offer(APP).await;
    let refused = json!({ "management": "other_author", "app": APP });
    assert_eq!(offer["refused"], refused);

    written(&shelf, "2.0.0", (1, 2));
    assert_blocked(&world, "signature").await;
    shelf.relist(APP, &[("authorSignature", json!("Ada"))]);
    assert_blocked(&world, "author").await;

    written(&shelf, "2.0.0", (1, 1));
    world.sync().await;
    world.take_offer(APP).await;
    assert_eq!(managed(&world).await["installedVersion"], "2.0.0");
}

#[tokio::test]
async fn an_app_without_an_author_gets_one_with_its_first_signed_update() {
    let (world, shelf) = by_author(None).await;
    put_out(&shelf, "2.0.0", Some(1));
    world.sync().await;
    world.take_offer(APP).await;
    let app = managed(&world).await;
    assert_eq!(app["authorQuestion"], Value::Null);

    put_out(&shelf, "3.0.0", None);
    assert_blocked(&world, NOT_THE_AUTHOR).await;

    let older = &app["versions"][1];
    let back = json!({
        "digest": older["digest"], "expectedRevision": app["revision"],
        "permissions": wanted(older), "connections": edges(older),
    });
    let path = format!("/admin/apps/{APP}/version");
    let (status, body) = world.admin_send("POST", &path, back).await;
    assert_eq!(status, 302, "{body}");
    assert_eq!(managed(&world).await["installedVersion"], "1.0.0");
    assert_blocked(&world, NOT_THE_AUTHOR).await;
}

#[tokio::test]
async fn a_file_of_a_manager_brings_no_other_author_either() {
    let (world, shelf, secret) = opened().await;
    put_out(&shelf, "1.0.0", Some(1));
    world.applied(&secret, &wanting(&shelf, "1.0.0")).await;

    for author in [None, Some(2)] {
        put_out(&shelf, "2.0.0", author);
        let wanted = json!({ "wanted": wanting(&shelf, "2.0.0") });
        let (status, said) = world.tell(&secret, "/manage/v1/plan", wanted).await;
        assert_eq!(
            (status, &said["code"]),
            (409, &json!("other_author")),
            "{said}"
        );
        assert!(said.to_string().contains(NOT_THE_AUTHOR), "{said}");
    }

    put_out(&shelf, "2.0.0", Some(3));
    shelf.announce(&[("keyChanges", json!([change(1, 2), change(2, 3)]))]);
    world.applied(&secret, &wanting(&shelf, "2.0.0")).await;
    assert_eq!(managed(&world).await["installedVersion"], "2.0.0");
}

#[tokio::test]
async fn a_plan_says_which_change_of_a_key_was_passed_over() {
    let (world, shelf, secret) = opened().await;
    put_out(&shelf, "1.0.0", Some(1));
    world.applied(&secret, &wanting(&shelf, "1.0.0")).await;
    let lesser = ["apps:read", "apps:write", "apps:approve"];
    let lesser = world
        .manager_key("terraform-prod", &lesser, json!({}))
        .await;
    let mut forged = change(1, 2);
    forged["signature"] = change(2, 1)["signature"].clone();

    for (author, field, expected) in [(1, "notes", 200), (2, "problems", 409)] {
        put_out(&shelf, "2.0.0", Some(author));
        shelf.announce(&[("keyChanges", json!([forged.clone()]))]);
        for (key, is_told) in [(&secret, true), (&lesser, false)] {
            let wanted = json!({ "wanted": wanting(&shelf, "2.0.0") });
            let (status, said) = world.tell(key, "/manage/v1/plan", wanted).await;
            assert_eq!(status, expected, "{said}");
            assert_eq!(said[field].to_string().contains(SKIPPED), is_told, "{said}");
        }
    }
}

#[tokio::test]
async fn a_removed_app_keeps_its_author_as_long_as_its_data_stays() {
    let (world, shelf) = by_author(Some(1)).await;
    shelf.announce(&[("keyChanges", json!([change(1, 2)]))]);
    world.sync().await;
    let app = format!("/admin/apps/{APP}");
    world.turn_off(APP).await;
    let (status, body) = world.admin_send("DELETE", &app, json!({})).await;
    assert_eq!(status, 302, "{body}");

    for author in [None, Some(3)] {
        put_out(&shelf, "2.0.0", author);
        assert_blocked(&world, "Delete that data").await;
    }
    put_out(&shelf, "2.0.0", Some(1));
    assert_blocked(&world, A_FORMER_KEY).await;

    let data = format!("{app}/data");
    let (status, body) = world.admin_send("DELETE", &data, json!({})).await;
    assert_eq!(status, 302, "{body}");
    world.take_offer(APP).await;
    assert_eq!(managed(&world).await["installedVersion"], "2.0.0");
}

#[tokio::test]
async fn keys_the_author_changed_are_followed_without_a_question() {
    let (world, shelf) = by_author(Some(1)).await;
    put_out(&shelf, "2.0.0", Some(3));
    let forged = json!({ "id": APP, "from": key(1), "to": key(4), "signature": "00" });
    let unreadable = json!({ "id": APP, "from": 7 });
    let changes = json!([change(2, 3), forged, unreadable, "change", change(1, 2)]);
    shelf.announce(&[("keyChanges", changes)]);

    world.sync().await;

    assert_eq!(managed(&world).await["authorQuestion"], Value::Null);
    world.take_offer(APP).await;
    put_out(&shelf, "3.0.0", Some(1));
    shelf.announce(&[("keyChanges", json!([change(3, 1), change(1, 2)]))]);
    assert_blocked(&world, A_FORMER_KEY).await;
}

#[tokio::test]
async fn a_key_the_source_replaced_counts_only_after_an_administrator_said_yes() {
    let (world, shelf) = by_author(Some(1)).await;
    put_out(&shelf, "2.0.0", Some(2));
    shelf.announce(&[("keyChanges", json!([replaced(1, 2)]))]);

    assert_blocked(&world, NOT_THE_AUTHOR).await;

    let asked = |declined: bool| {
        json!({
            "source": "Fixtures",
            "oldKey": key(1),
            "newKey": key(2),
            "isDeclined": declined,
        })
    };
    assert_eq!(managed(&world).await["authorQuestion"], asked(false));
    let page = world
        .page(&format!("/store/apps/{APP}"), "store/App", "app")
        .await;
    assert_eq!(page["authorQuestion"], asked(false));

    for other in [(1, 3), (3, 2)] {
        assert_eq!(answered(&world, other, true).await, 422);
        assert_eq!(managed(&world).await["authorQuestion"], asked(false));
    }
    assert_eq!(answered(&world, (1, 2), false).await, 302);
    assert_blocked(&world, NOT_THE_AUTHOR).await;
    assert_eq!(managed(&world).await["authorQuestion"], asked(true));

    assert_eq!(answered(&world, (1, 2), true).await, 302);
    assert_eq!(managed(&world).await["authorQuestion"], Value::Null);
    world.take_offer(APP).await;
    assert_eq!(managed(&world).await["installedVersion"], "2.0.0");
}

#[tokio::test]
async fn the_page_says_who_wrote_an_app_and_where_it_came_from() {
    let (world, shelf) = by_author(Some(1)).await;

    let app = managed(&world).await;
    let engine = world.page("/admin/store", "admin/Store", "engine").await;

    assert_eq!(app["publisher"], "Unknown Maker");
    assert_eq!(app["source"], "Fixtures");
    assert_eq!(engine["versions"][0]["authorKey"], key(1));

    shelf.announce(&[("keyChanges", json!([change(1, 2)]))]);
    world.sync().await;
    let engine = world.page("/admin/store", "admin/Store", "engine").await;
    assert_eq!(engine["versions"][0]["authorKey"], key(1));
}
