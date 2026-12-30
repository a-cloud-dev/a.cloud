use std::fs;
use std::path::{Path, PathBuf};

use acloud_core::Cloud;
use acloud_core::testing::aging::age_versions;
use acloud_core::testing::plugin_store::garble_manifest;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, edges, release, wanted};
use crate::component_http::world::World;

const TAIL: &str = "chain-tail";
const MIDDLE: &str = "chain-middle";
const OTHER: &str = "chain-other";
const WASM: &[u8] = b"\0asm";

fn files(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).expect("a folder");
    let paths = entries.map(|entry| entry.expect("an entry").path());
    paths
        .flat_map(|path| {
            if path.is_dir() {
                files(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

fn only_code(world: &World) -> PathBuf {
    let mut found = files(&world.database.blob_directory());
    found.retain(|path| fs::read(path).expect("a blob").starts_with(WASM));
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

async fn updated() -> (World, Shelf, PathBuf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[release(TAIL, "1.0.0", Fixture::Tail)]);
    world.subscribe(&shelf).await;
    world.take_offer(TAIL).await;
    let code = only_code(&world);
    shelf.publish(&[release(TAIL, "2.0.0", Fixture::UpgradedTail)]);
    world.sync().await;
    world.take_offer(TAIL).await;
    (world, shelf, code)
}

async fn app(world: &World, id: &str) -> Value {
    let path = format!("/admin/apps/{id}");
    world.page(&path, "admin/App", "app").await
}

async fn go_back(world: &World, id: &str, app: &Value) -> (u16, String) {
    let older = &app["versions"][1];
    let back = json!({
        "digest": older["digest"],
        "expectedRevision": app["revision"],
        "permissions": wanted(older),
        "connections": edges(older),
    });
    let path = format!("/admin/apps/{id}/version");
    world.admin_send("POST", &path, back).await
}

async fn assert_refused(world: &World, fault: &str) {
    let before = app(world, TAIL).await;
    assert_eq!(before["versions"][1]["unusable"], fault);
    assert_eq!(before["versions"][0]["unusable"], Value::Null);
    let (status, body) = go_back(world, TAIL, &before).await;
    assert_eq!(status, 422, "{body}");
    assert!(body.contains(fault), "{body}");
    assert_eq!(app(world, TAIL).await["revision"], before["revision"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_whose_package_is_damaged_or_missing_says_so_and_is_refused() {
    let (world, _shelf, code) = updated().await;
    let whole = fs::read(&code).expect("the code");
    assert_eq!(
        app(&world, TAIL).await["versions"][1]["unusable"],
        Value::Null
    );

    fs::write(&code, &whole[..whole.len() / 2]).expect("damaged");
    assert_refused(&world, "damaged").await;

    fs::remove_file(&code).expect("removed");
    assert_refused(&world, "missing").await;

    fs::write(&code, &whole).expect("restored");
    let restored = app(&world, TAIL).await;
    assert_eq!(restored["versions"][1]["unusable"], Value::Null);
    let (status, body) = go_back(&world, TAIL, &restored).await;
    assert_eq!(status, 302, "{body}");
    assert_eq!(app(&world, TAIL).await["versions"][1]["isCurrent"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_whose_manifest_cannot_be_read_is_listed_as_damaged_and_refused() {
    let (world, _shelf, _) = updated().await;
    let cloud = world.app.resolve::<Cloud>().await;
    garble_manifest(&cloud.db, TAIL, "1.0.0")
        .await
        .expect("a garbled manifest");

    assert_refused(&world, "damaged").await;
}

async fn take(world: &World, shelf: &Shelf, releases: &[Release]) {
    shelf.publish(releases);
    world.sync().await;
    for release in releases {
        world.take_offer(release.id).await;
    }
}

async fn switch(world: &World, id: &str, is_on: bool) {
    let path = format!("/admin/apps/{id}/enabled");
    let body = json!({ "enabled": is_on });
    let (status, said) = world.admin_send("PUT", &path, body).await;
    assert_eq!(status, 302, "{said}");
}

async fn assert_blocked(world: &World, id: &str, fault: &str, by: &[&str]) {
    let shown = app(world, id).await;
    let older = &shown["versions"][1];
    assert_eq!(older["unusable"], fault, "{older}");
    assert_eq!(older["blockedBy"], json!(by));
    let (status, body) = go_back(world, id, &shown).await;
    assert_eq!(status, 422, "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_without_the_app_it_needs_names_that_app_and_is_refused() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    let tail = || release(TAIL, "1.0.0", Fixture::Tail);
    let other = || release(OTHER, "1.0.0", Fixture::Tail);
    shelf.publish(&[]);
    world.subscribe(&shelf).await;
    take(&world, &shelf, &[tail()]).await;
    take(&world, &shelf, &[release(MIDDLE, "1.0.0", Fixture::Middle)]).await;
    take(&world, &shelf, &[release(MIDDLE, "2.0.0", Fixture::Badge)]).await;
    let shown = app(&world, MIDDLE).await;
    assert_eq!(shown["versions"][1]["unusable"], Value::Null);

    switch(&world, TAIL, false).await;
    assert_blocked(&world, MIDDLE, "needsApp", &["App chain-tail"]).await;

    take(&world, &shelf, &[other()]).await;
    switch(&world, TAIL, true).await;
    let both = ["App chain-other", "App chain-tail"];
    assert_blocked(&world, MIDDLE, "severalApps", &both).await;

    for id in [TAIL, OTHER] {
        switch(&world, id, false).await;
        let path = format!("/admin/apps/{id}");
        let (status, body) = world.admin_send("DELETE", &path, json!({})).await;
        assert_eq!(status, 302, "{body}");
    }
    assert_blocked(&world, MIDDLE, "needsApp", &[]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_another_app_cannot_work_with_names_that_app_and_is_refused() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[]);
    world.subscribe(&shelf).await;
    take(&world, &shelf, &[release(TAIL, "1.0.0", Fixture::Badge)]).await;
    take(&world, &shelf, &[release(TAIL, "2.0.0", Fixture::Tail)]).await;
    take(&world, &shelf, &[release(MIDDLE, "1.0.0", Fixture::Middle)]).await;

    assert_blocked(&world, TAIL, "stillNeeded", &["App chain-middle"]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_version_that_is_still_there_is_offered_as_the_way_back() {
    let (world, shelf, _) = updated().await;
    let two_shown = app(&world, TAIL).await;
    take(&world, &shelf, &[release(TAIL, "3.0.0", Fixture::Tail)]).await;
    let cloud = world.app.resolve::<Cloud>().await;
    age_versions(&cloud.db).await.expect("older");
    world.app.tick("sweep-storage").await.expect("swept");

    let shown = app(&world, TAIL).await;
    let versions = shown["versions"].as_array().expect("versions");
    let numbers: Vec<_> = versions.iter().map(|one| &one["version"]).collect();
    assert_eq!(numbers, ["3.0.0", "2.0.0"]);
    let (status, body) = go_back(&world, TAIL, &two_shown).await;
    assert_eq!(status, 404, "{body}");
    let (status, body) = go_back(&world, TAIL, &shown).await;
    assert_eq!(status, 302, "{body}");
    assert_eq!(app(&world, TAIL).await["versions"][1]["isCurrent"], true);
}
