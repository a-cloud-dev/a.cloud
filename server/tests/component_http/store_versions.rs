use std::fs;
use std::path::{Path, PathBuf};

use acloud_core::Cloud;
use acloud_core::testing::plugin_store::garble_manifest;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Shelf, edges, release, wanted};
use crate::component_http::world::World;

const TAIL: &str = "chain-tail";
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

async fn app(world: &World) -> Value {
    let path = format!("/admin/apps/{TAIL}");
    world.page(&path, "admin/App", "app").await
}

async fn go_back(world: &World, app: &Value) -> (u16, String) {
    let older = &app["versions"][1];
    let back = json!({
        "digest": older["digest"],
        "expectedRevision": app["revision"],
        "permissions": wanted(older),
        "connections": edges(older),
    });
    let path = format!("/admin/apps/{TAIL}/version");
    world.admin_send("POST", &path, back).await
}

async fn assert_refused(world: &World, fault: &str) {
    let before = app(world).await;
    assert_eq!(before["versions"][1]["unusable"], fault);
    assert_eq!(before["versions"][0]["unusable"], Value::Null);
    let (status, body) = go_back(world, &before).await;
    assert_eq!(status, 422, "{body}");
    assert!(body.contains(fault), "{body}");
    assert_eq!(app(world).await["revision"], before["revision"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_whose_package_is_damaged_or_missing_says_so_and_is_refused() {
    let (world, _shelf, code) = updated().await;
    let whole = fs::read(&code).expect("the code");
    assert_eq!(app(&world).await["versions"][1]["unusable"], Value::Null);

    fs::write(&code, &whole[..whole.len() / 2]).expect("damaged");
    assert_refused(&world, "damaged").await;

    fs::remove_file(&code).expect("removed");
    assert_refused(&world, "missing").await;

    fs::write(&code, &whole).expect("restored");
    let restored = app(&world).await;
    assert_eq!(restored["versions"][1]["unusable"], Value::Null);
    let (status, body) = go_back(&world, &restored).await;
    assert_eq!(status, 302, "{body}");
    assert_eq!(app(&world).await["versions"][1]["isCurrent"], true);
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
