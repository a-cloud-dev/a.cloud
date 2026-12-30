use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_open::{given, prop, save};
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::World;

const PLUGIN: &str = "gallery";
const PAGE: &str = r#"{"name":"Gallery","icon":"folder","nav":[]}"#;
const LINKED: &str = "[[begins]]\nwhat = \"event\"\nicon = \"calendar\"\npath = \"/?new=1\"\n\
    names = { en = \"Create event\", de = \"Termin erstellen\" }\n\
    takes = { title = \"line\", files = \"files\" }\n";
const COPIED: &str = "[[begins]]\nwhat = \"mail\"\nicon = \"inbox\"\npath = \"/new\"\n\
    names = { en = \"Send by mail\" }\ntakes = { title = \"line\", files = \"copies\" }\n";

fn app(sections: &'static str) -> Release {
    let mut release = release(PLUGIN, "1.0.0", Fixture::Gallery);
    release.scopes = r#""acloud:platform/files""#;
    release.sections = sections;
    release.assets.push(("page/page.js", b"export {}".to_vec()));
    release.assets.push(("page/page.json", PAGE.into()));
    release
}

async fn installed(sections: &'static str) -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[app(sections)]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    (world, shelf)
}

async fn send(world: &World, put: bool, path: &str, body: Value) -> (u16, Value) {
    let path = path.to_owned();
    let request = if put {
        world.app.put(path)
    } else {
        world.app.post(path)
    };
    let response = request
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .json(body)
        .await;
    let body = serde_json::from_str(&response.text()).unwrap_or(Value::Null);
    (response.status().as_u16(), body)
}

async fn hand_over(world: &World, what: &str, node: i64, from: Option<&str>) -> (u16, Value) {
    hand_all(world, what, &[node], from).await
}

async fn hand_all(world: &World, what: &str, nodes: &[i64], from: Option<&str>) -> (u16, Value) {
    let path = format!("/account/app-files/{PLUGIN}/begun");
    let body = json!({ "what": what, "nodes": nodes, "from": from });
    send(world, false, &path, body).await
}

async fn begins(world: &World) -> Value {
    prop(world, &world.member, "/account/app-files", "begins").await
}

#[tokio::test]
async fn an_app_offers_what_can_begin_in_it_while_it_is_there_and_may_be_used() {
    let (world, _shelf) = installed(LINKED).await;

    let offered = begins(&world).await;
    assert_eq!(offered["defaults"], json!({}));
    assert_eq!(
        offered["apps"][0]["offers"],
        json!([{
            "what": "event", "name": "Create event", "icon": "calendar", "path": "/?new=1",
            "takes": { "title": "line", "files": "files" }, "needs": [],
        }])
    );

    let off = json!({ "enabled": false });
    let path = format!("/admin/apps/{PLUGIN}/enabled");
    assert!(world.admin_send("PUT", &path, off).await.0 < 400);
    assert_eq!(begins(&world).await, json!({ "apps": [], "defaults": {} }));
}

#[tokio::test]
async fn without_the_right_to_files_the_form_is_offered_without_them() {
    let (world, _shelf) = installed(LINKED).await;
    let node = save(&world, &world.member, "offer.pdf").await;
    let withheld = json!({
        "plugin": PLUGIN, "capability": "acloud:platform/files", "granted": false,
    });

    let path = "/admin/plugins/components/grants";
    assert_eq!(world.admin_send("PUT", path, withheld).await.0, 302);

    let offered = begins(&world).await;
    assert_eq!(
        offered["apps"][0]["offers"][0]["takes"],
        json!({ "title": "line" })
    );
    assert_eq!(hand_over(&world, "event", node, None).await.0, 404);
}

#[tokio::test]
async fn a_linked_file_is_given_when_the_person_saves_and_can_be_taken_back() {
    let (world, _shelf) = installed(LINKED).await;
    let node = save(&world, &world.member, "offer.pdf").await;
    assert!(given(&world, &world.member).await.is_empty());

    let (status, answer) = hand_over(&world, "event", node, None).await;

    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        answer,
        json!([{ "id": node.to_string(), "isCopy": false, "isNew": true }])
    );
    assert_eq!(given(&world, &world.member).await, [(node, false)]);
    let path = format!("/account/app-files/{PLUGIN}/{node}");
    let taken = world.app.delete(path).acting_as(&world.member);
    let taken = taken.header("x-acloud-zone", "admin").await;
    assert!(taken.status().as_u16() < 400);
    assert!(given(&world, &world.member).await.is_empty());
}

async fn take_back(world: &World, links: &[i64], copies: &[&str]) -> u16 {
    let path = format!("/account/app-files/{PLUGIN}/begun/back");
    let body = json!({ "links": links, "copies": copies });
    send(world, false, &path, body).await.0
}

#[tokio::test]
async fn what_a_failed_save_handed_over_is_taken_back_and_nothing_else() {
    let (world, _shelf) = installed(LINKED).await;
    let node = save(&world, &world.member, "offer.pdf").await;
    let other = save(&world, &world.member, "plan.pdf").await;
    let none = save(&world, &world.admin, "salaries.pdf").await;

    assert_eq!(hand_all(&world, "event", &[node, none], None).await.0, 404);
    assert!(given(&world, &world.member).await.is_empty());
    assert_eq!(hand_all(&world, "event", &[], None).await.0, 422);
    assert_eq!(hand_all(&world, "event", &[node; 21], None).await.0, 422);

    assert_eq!(hand_over(&world, "event", other, None).await.0, 200);
    let (_, answer) = hand_all(&world, "event", &[node, other], None).await;
    assert_eq!(answer[0]["isNew"], true);
    assert_eq!(answer[1]["isNew"], false);
    assert_eq!(take_back(&world, &[node], &[]).await, 204);
    assert_eq!(given(&world, &world.member).await, [(other, false)]);
    assert_eq!(take_back(&world, &[node], &["absent"]).await, 204);
}

#[tokio::test]
async fn a_copy_gives_the_app_nothing_in_files() {
    let (world, _shelf) = installed(COPIED).await;
    let node = save(&world, &world.member, "offer.pdf").await;

    let (status, answer) = hand_over(&world, "mail", node, None).await;

    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer[0]["isCopy"], true);
    assert_ne!(answer[0]["id"], node.to_string());
    assert!(given(&world, &world.member).await.is_empty());
}

#[tokio::test]
async fn a_file_of_others_and_one_the_giving_app_never_had_are_refused() {
    let (world, _shelf) = installed(LINKED).await;
    let mine = save(&world, &world.member, "offer.pdf").await;
    let theirs = save(&world, &world.admin, "salaries.pdf").await;

    assert_eq!(hand_over(&world, "event", theirs, None).await.0, 404);
    assert_eq!(hand_over(&world, "event", mine, Some(PLUGIN)).await.0, 404);
    assert_eq!(
        hand_over(&world, "event", mine, Some("absent")).await.0,
        404
    );
    assert_eq!(hand_over(&world, "task", mine, None).await.0, 404);
    assert!(given(&world, &world.member).await.is_empty());

    let forged = world
        .app
        .post(format!("/account/app-files/{PLUGIN}/begun"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("sec-fetch-site", "cross-site")
        .header("content-type", "application/json")
        .json(json!({ "what": "event", "nodes": [mine] }))
        .await;
    assert_eq!(forged.status().as_u16(), 403);
}

#[tokio::test]
async fn the_persons_default_goes_before_the_administrators_and_opens_no_file() {
    let (world, _shelf) = installed(LINKED).await;
    let path = format!("/admin/apps/{PLUGIN}/begins");
    let wanted = json!({ "what": "event", "isDefault": true });

    assert_eq!(send(&world, true, &path, wanted.clone()).await.0, 403);
    assert!(world.admin_send("PUT", &path, wanted).await.0 < 400);
    assert_eq!(begins(&world).await["defaults"], json!({ "event": PLUGIN }));

    let unknown = json!({ "what": "task", "app": PLUGIN });
    assert_eq!(send(&world, true, "/account/begins", unknown).await.0, 404);
    let mine = json!({ "what": "event", "app": PLUGIN });
    assert!(send(&world, true, "/account/begins", mine).await.0 < 400);
    let openers = prop(&world, &world.member, "/account/app-files", "openers").await;
    assert_eq!(openers["defaults"], json!({}));
    let none = json!({ "what": "event", "app": null });
    assert!(send(&world, true, "/account/begins", none).await.0 < 400);
    assert_eq!(begins(&world).await["defaults"], json!({ "event": PLUGIN }));
}

#[tokio::test]
async fn an_update_that_begins_to_take_copies_says_so() {
    let (world, shelf) = installed(LINKED).await;
    let mut next = app(COPIED);
    next.version = "1.1.0";
    shelf.publish(&[next]);
    world.sync().await;

    let offer = world.offer(PLUGIN).await;

    assert_eq!(offer["isNewlyTakingCopies"], true, "{offer}");
    assert_eq!(offer["isAskingForMore"], true);
    world.take_offer(PLUGIN).await;
}
