use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::store_drive::{PLUGIN, choose, gallery, save};
use crate::component_http::store_world::Shelf;
use crate::component_http::world::World;

pub async fn gallery_world() -> World {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[gallery()]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    world
}

pub struct Answer {
    pub status: u16,
    pub body: Value,
}

pub async fn look(world: &World, account: &app::support::Account, node: i64) -> Answer {
    let response = world
        .app
        .get(format!("/account/app-files/{PLUGIN}/{node}"))
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .await;
    Answer {
        status: response.status().as_u16(),
        body: serde_json::from_str(&response.text()).unwrap_or(Value::Null),
    }
}

async fn act(world: &World, account: &app::support::Account, path: String, body: Value) -> u16 {
    world
        .app
        .post(format!("/account/app-files/{path}"))
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .json(body)
        .await
        .status()
        .as_u16()
}

async fn rename(world: &World, account: &app::support::Account, node: i64, name: &str) -> u16 {
    let path = format!("{PLUGIN}/{node}/name");
    act(world, account, path, json!({ "name": name })).await
}

#[tokio::test]
async fn a_person_renames_and_restores_a_file_an_app_was_given() {
    let world = gallery_world().await;
    let node = save(&world, &world.member, "a.txt", "first version").await;
    save(&world, &world.member, "a.txt", "second version").await;
    choose(&world, &world.member, node).await;

    let seen = look(&world, &world.member, node).await;
    assert_eq!(seen.status, 200);
    assert_eq!(seen.body["name"], "a.txt");
    assert_eq!(seen.body["canShare"], true);
    assert_eq!(seen.body["place"]["kind"], "root");

    assert_eq!(rename(&world, &world.member, node, "b.txt").await, 204);
    assert_eq!(
        look(&world, &world.member, node).await.body["name"],
        "b.txt"
    );

    let versions = world
        .app
        .get(format!("/files/{node}/versions"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;
    let listed: Value = serde_json::from_str(&versions.text()).expect("versions");
    let earlier = listed[0]["id"].as_i64().expect("an earlier version");
    let path = format!("{PLUGIN}/{node}/versions/{earlier}");
    assert_eq!(act(&world, &world.member, path, json!({})).await, 204);

    let other = save(&world, &world.member, "other.txt", "other").await;
    save(&world, &world.member, "other.txt", "other, changed").await;
    let theirs = world
        .app
        .get(format!("/files/{other}/versions"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;
    let listed: Value = serde_json::from_str(&theirs.text()).expect("versions");
    let foreign = listed[0]["id"].as_i64().expect("an earlier version");
    let path = format!("{PLUGIN}/{node}/versions/{foreign}");
    assert_eq!(act(&world, &world.member, path, json!({})).await, 404);
}

#[tokio::test]
async fn a_file_the_app_was_never_given_has_no_actions() {
    let world = gallery_world().await;
    let given = save(&world, &world.member, "given.txt", "given").await;
    let kept = save(&world, &world.member, "kept.txt", "kept").await;
    assert_eq!(look(&world, &world.member, given).await.status, 404);

    choose(&world, &world.member, given).await;

    assert_eq!(look(&world, &world.member, kept).await.status, 404);
    assert_eq!(rename(&world, &world.member, kept, "taken.txt").await, 404);
    assert_eq!(look(&world, &world.admin, given).await.status, 404);
}

#[tokio::test]
async fn a_file_a_person_may_only_read_is_neither_shared_nor_renamed() {
    let world = gallery_world().await;
    let node = save(&world, &world.admin, "theirs.txt", "theirs").await;
    let shared = world
        .app
        .post(format!("/files/{node}/shares"))
        .acting_as(&world.admin)
        .header("x-acloud-zone", "admin")
        .header("content-type", "application/json")
        .json(
            json!({ "grantee": { "kind": "user", "id": world.member.user.id }, "role": "viewer" }),
        )
        .await;
    shared.assert_status(201);
    choose(&world, &world.member, node).await;

    let seen = look(&world, &world.member, node).await;
    assert_eq!(seen.status, 200);
    assert_eq!(seen.body["canShare"], false);
    assert_eq!(seen.body["canEdit"], false);
    assert_eq!(rename(&world, &world.member, node, "mine.txt").await, 403);
}

#[tokio::test]
async fn a_file_taken_away_meanwhile_is_not_acted_on() {
    let world = gallery_world().await;
    let node = save(&world, &world.member, "a.txt", "first").await;
    choose(&world, &world.member, node).await;
    assert_eq!(look(&world, &world.member, node).await.status, 200);

    let trashed = world
        .app
        .post("/files/actions")
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .json(json!({ "action": "trash", "ids": [node] }))
        .await;
    assert!(trashed.status().is_redirection(), "{}", trashed.status());

    assert_eq!(look(&world, &world.member, node).await.status, 404);
    assert_eq!(rename(&world, &world.member, node, "b.txt").await, 404);
}
