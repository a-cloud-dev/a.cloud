use acloud_core::Cloud;
use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::store_drive::{PLUGIN, save};
use crate::component_http::store_file_actions::{gallery_world, look};
use crate::component_http::world::World;

async fn make(world: &World, account: &Account, name: &str, write: bool) -> (u16, Value) {
    let response = world
        .app
        .post(format!("/account/app-files/{PLUGIN}/folders"))
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .json(json!({ "name": name, "write": write }))
        .await;
    let body = serde_json::from_str(&response.text()).unwrap_or(Value::Null);
    (response.status().as_u16(), body)
}

async fn given(world: &World, account: &Account) -> Vec<(i64, bool, bool)> {
    let response = world
        .app
        .get("/account/app-files")
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .await;
    response.assert_ok();
    let list = response.assert_inertia().prop("given").cloned();
    list.and_then(|one| one.as_array().cloned())
        .expect("the given files")
        .iter()
        .map(|one| {
            (
                one["node"].as_i64().expect("node"),
                one["isDir"].as_bool().expect("kind"),
                one["write"].as_bool().expect("write"),
            )
        })
        .collect()
}

async fn folders(world: &World, account: &Account, name: &str) -> Vec<i64> {
    let cloud = world.app.resolve::<Cloud>().await;
    let found = cloud.files().search(account.user.id, name, 20).await;
    found
        .expect("search")
        .into_iter()
        .filter(|entry| entry.node.is_dir)
        .map(|entry| entry.node.id)
        .collect()
}

#[tokio::test]
async fn a_new_folder_is_made_and_it_alone_is_given() {
    let world = gallery_world().await;
    let beside = save(&world, &world.member, "beside.txt", "private").await;

    let (status, made) = make(&world, &world.member, "Scans", true).await;

    assert_eq!(status, 200);
    assert_eq!(made["name"], "Scans");
    let folder = made["id"].as_i64().expect("id");
    assert_eq!(given(&world, &world.member).await, [(folder, true, true)]);
    assert_eq!(look(&world, &world.member, folder).await.status, 200);
    assert_ne!(look(&world, &world.member, beside).await.status, 200);
}

#[tokio::test]
async fn a_folder_that_has_the_name_already_is_not_opened() {
    let world = gallery_world().await;
    let cloud = world.app.resolve::<Cloud>().await;
    let person = world.member.user.id;
    let root = cloud.files().root(person).await.expect("root").node.id;
    let kept = cloud.files().create_dir(person, root, "Gallery").await;
    let kept = kept.expect("folder").node.id;

    let (status, made) = make(&world, &world.member, "Gallery", false).await;

    assert_eq!(status, 200);
    assert_eq!(made["name"], "Gallery (1)");
    let folder = made["id"].as_i64().expect("id");
    assert_ne!(folder, kept);
    assert_eq!(given(&world, &world.member).await, [(folder, true, false)]);
    assert_ne!(look(&world, &world.member, kept).await.status, 200);
}

#[tokio::test]
async fn a_person_who_may_not_make_folders_is_refused_and_nothing_is_given() {
    let world = gallery_world().await;
    let rule = json!({
        "name": "No new files", "description": null, "effect": "deny",
        "actions": ["files.node.create"], "principal": null, "scope": null,
        "condition": "always", "conditionRole": null, "enabled": true
    });
    let (status, _) = world.admin_send("POST", "/admin/iam/rules", rule).await;
    assert_eq!(status, 302);

    assert_eq!(make(&world, &world.member, "Scans", true).await.0, 403);

    assert!(folders(&world, &world.member, "Scans").await.is_empty());
    assert!(given(&world, &world.member).await.is_empty());
}

#[tokio::test]
async fn a_name_files_would_not_take_makes_nothing() {
    let world = gallery_world().await;

    assert_eq!(make(&world, &world.member, "a/b", false).await.0, 422);

    assert!(given(&world, &world.member).await.is_empty());
}

#[tokio::test]
async fn a_page_of_an_app_gives_itself_nothing_at_its_own_addresses() {
    let world = gallery_world().await;
    let node = save(&world, &world.member, "beside.txt", "private").await;

    for (path, sent) in [
        ("choices", json!({ "node": node, "write": true })),
        ("choices/folders", json!({ "name": "Scans", "write": true })),
    ] {
        world
            .app
            .post(format!("/apps/{PLUGIN}/{path}"))
            .acting_as(&world.member)
            .header("x-acloud-zone", "admin")
            .json(sent)
            .await;
    }

    assert!(given(&world, &world.member).await.is_empty());
    assert!(folders(&world, &world.member, "Scans").await.is_empty());
}
