use acloud_core::Cloud;
use acloud_core::testing::filing::Put;
use acloud_files::blobs::BlobStream;
use app::support::Account;
use bytes::Bytes;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::World;

pub const PLUGIN: &str = "gallery";
const PAGE: &str = r#"{"name":"Gallery","icon":"folder","nav":[]}"#;

pub fn gallery() -> Release {
    let mut release = release(PLUGIN, "1.0.0", Fixture::Gallery);
    release.scopes = r#""acloud:platform/files""#;
    release.assets.push(("page/page.js", b"export {}".to_vec()));
    release.assets.push(("page/page.json", PAGE.into()));
    release
}

pub async fn save(world: &World, account: &Account, name: &str, content: &'static str) -> i64 {
    let cloud = world.app.resolve::<Cloud>().await;
    let stream: BlobStream = Box::pin(futures_util::stream::iter([Ok::<_, std::io::Error>(
        Bytes::from(content),
    )]));
    let blob = cloud.blobs.store(stream, None, ()).await.expect("blob").0;
    let person = account.user.id;
    let root = cloud.files().root(person).await.expect("root").node.id;
    let written = cloud.files().put(person, Put::new(root, name, blob)).await;
    written.expect("file").entry.node.id
}

pub async fn choose(world: &World, account: &Account, node: i64) {
    let response = world
        .app
        .post(format!("/account/app-files/{PLUGIN}"))
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .header("content-type", "application/json")
        .json(json!({ "node": node, "write": false }))
        .await;
    response.assert_status(204);
}

async fn links(world: &World, account: &Account, node: i64) -> Value {
    let response = world
        .app
        .get(format!("/apps/{PLUGIN}/{node}"))
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .await;
    response.assert_ok();
    response
        .assert_inertia()
        .prop("files")
        .cloned()
        .expect("the files of the page")
}

struct Fetched {
    status: u16,
    body: String,
    headers: axum::http::HeaderMap,
}

async fn fetch(world: &World, account: &Account, url: &str, range: Option<&str>) -> Fetched {
    let mut request = world
        .app
        .get(url)
        .acting_as(account)
        .header("x-acloud-zone", "admin");
    if let Some(range) = range {
        request = request.header("range", range);
    }
    let response = request.await;
    Fetched {
        status: response.status().as_u16(),
        body: response.text(),
        headers: response.headers().clone(),
    }
}

fn link(files: &Value, key: &str) -> String {
    files[key].as_str().expect("an address").to_owned()
}

async fn delivers(world: &World, url: &str, save_url: &str) {
    let whole = fetch(world, &world.member, url, None).await;
    assert_eq!((whole.status, whole.body.as_str()), (200, "first version"));
    let header = |name: &str| {
        let found = whole
            .headers
            .get(name)
            .and_then(|value| value.to_str().ok());
        found.unwrap_or_default().to_owned()
    };
    assert_eq!(header("x-content-type-options"), "nosniff");
    assert!(header("content-security-policy").starts_with("sandbox;"));
    assert!(header("content-disposition").starts_with("inline;"));
    let part = fetch(world, &world.member, url, Some("bytes=0-4")).await;
    assert_eq!((part.status, part.body.as_str()), (206, "first"));
    let saved = fetch(world, &world.member, save_url, None).await;
    let disposition = saved.headers["content-disposition"].to_str().unwrap_or("");
    assert!(disposition.starts_with("attachment;"), "{disposition}");
}

#[tokio::test]
async fn a_page_shows_a_chosen_drive_file_to_viewers_who_may_read_it() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[gallery()]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    let node = save(&world, &world.member, "a.txt", "first version").await;

    let unchosen = link(&links(&world, &world.member, node).await, "file");
    assert_eq!(
        fetch(&world, &world.member, &unchosen, None).await.status,
        404
    );

    choose(&world, &world.member, node).await;
    let files = links(&world, &world.member, node).await;
    let url = link(&files, "file");
    delivers(&world, &url, &link(&files, "save")).await;

    assert_eq!(fetch(&world, &world.admin, &url, None).await.status, 404);
    let theirs = link(&links(&world, &world.admin, node).await, "file");
    assert_eq!(fetch(&world, &world.admin, &theirs, None).await.status, 404);
    let forged = url.replace(&format!("/{node}?"), &format!("/{}?", node + 1));
    assert_eq!(
        fetch(&world, &world.member, &forged, None).await.status,
        403
    );

    save(&world, &world.member, "a.txt", "second version").await;
    let newer = fetch(&world, &world.member, &url, None).await;
    assert_eq!(newer.body, "second version");

    let taken = world
        .app
        .delete(format!("/account/app-files/{PLUGIN}/{node}"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;
    assert!(taken.status().is_redirection(), "{}", taken.status());
    assert_eq!(fetch(&world, &world.member, &url, None).await.status, 404);
}
