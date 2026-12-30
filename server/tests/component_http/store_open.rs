use std::time::{Duration, Instant};

use acloud_core::Cloud;
use acloud_core::testing::filing::Put;
use acloud_files::Permissions;
use acloud_files::blobs::BlobStream;
use acloud_files::shares::{Grantee, Terms};
use app::support::Account;
use bytes::Bytes;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::clock::mute;
use crate::component_http::fixtures::Fixture;
use crate::component_http::part_client::WITHDRAWN;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::World;

const PLUGIN: &str = "gallery";
const PAGE: &str = r#"{"name":"Gallery","icon":"folder","nav":[]}"#;
const TEMPLATE: &str = "an empty document";
const SECTIONS: &str = "[[opens]]\nextensions = [\"docx\"]\npath = \"/open/{file}\"\nwrite = true\n\
    [[creates]]\nextension = \"docx\"\ntemplate = \"blank.docx\"\n[creates.names]\nen = \"Document\"\n";

fn writer() -> Release {
    let mut release = release(PLUGIN, "1.0.0", Fixture::Gallery);
    release.scopes = r#""acloud:platform/files""#;
    release.sections = SECTIONS;
    release.assets.push(("page/page.js", b"export {}".to_vec()));
    release.assets.push(("page/page.json", PAGE.into()));
    release.assets.push(("assets/blank.docx", TEMPLATE.into()));
    release
}

async fn installed() -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[writer()]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    (world, shelf)
}

async fn root(world: &World, account: &Account) -> i64 {
    let cloud = world.app.resolve::<Cloud>().await;
    cloud
        .files()
        .root(account.user.id)
        .await
        .expect("root")
        .node
        .id
}

pub async fn save(world: &World, account: &Account, name: &str) -> i64 {
    let cloud = world.app.resolve::<Cloud>().await;
    let stream: BlobStream = Box::pin(futures_util::stream::iter([Ok::<_, std::io::Error>(
        Bytes::from_static(b"text"),
    )]));
    let blob = cloud.blobs.store(stream, None, ()).await.expect("blob").0;
    let put = Put::new(root(world, account).await, name, blob);
    let written = cloud.files().put(account.user.id, put).await;
    written.expect("file").entry.node.id
}

async fn post(world: &World, account: &Account, path: String, body: Value) -> (u16, String) {
    let response = world
        .app
        .post(path)
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .header("content-type", "application/json")
        .json(body)
        .await;
    let to = response.headers().get("location");
    let to = to.and_then(|value| value.to_str().ok()).unwrap_or_default();
    (response.status().as_u16(), to.to_owned())
}

async fn open(world: &World, account: &Account, node: i64) -> (u16, String) {
    let body = json!({ "app": PLUGIN, "always": false });
    post(world, account, format!("/files/{node}/open"), body).await
}

pub async fn prop(world: &World, account: &Account, page: &str, name: &str) -> Value {
    let response = world
        .app
        .get(page)
        .acting_as(account)
        .header("x-acloud-zone", "admin")
        .await;
    response.assert_ok();
    response.assert_inertia().prop(name).cloned().expect("prop")
}

async fn loads_openers(world: &World, page: &str) -> bool {
    let response = world
        .app
        .get(page)
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;
    response.assert_ok();
    response.assert_inertia().prop("openers").is_some()
}

pub async fn given(world: &World, account: &Account) -> Vec<(i64, bool)> {
    let listed = prop(world, account, "/account/app-files", "given").await;
    listed
        .as_array()
        .expect("a list")
        .iter()
        .map(|one| {
            (
                one["node"].as_i64().unwrap_or_default(),
                one["write"] == true,
            )
        })
        .collect()
}

#[tokio::test]
async fn opening_gives_the_app_that_one_file_and_only_to_who_may_see_it() {
    let (world, _shelf) = installed().await;
    let file = save(&world, &world.member, "a.docx").await;
    let other = save(&world, &world.member, "a.png").await;
    let folder = root(&world, &world.member).await;

    assert_eq!(open(&world, &world.admin, file).await.0, 404);
    assert_eq!(open(&world, &world.member, other).await.0, 404);
    assert!(open(&world, &world.member, folder).await.0 >= 400);
    assert!(given(&world, &world.admin).await.is_empty());
    assert!(given(&world, &world.member).await.is_empty());

    let (status, to) = open(&world, &world.member, file).await;
    assert!((300..400).contains(&status), "{status}");
    assert!(to.ends_with(&format!("/apps/{PLUGIN}/open/{file}")), "{to}");
    assert_eq!(given(&world, &world.member).await, [(file, true)]);

    let cloud = world.app.resolve::<Cloud>().await;
    let terms = Terms {
        permissions: Permissions::READ,
        expires_at: None,
        password: None,
    };
    let with = Grantee::Person(world.admin.user.id);
    cloud
        .shares()
        .create(world.member.user.id, file, with, terms)
        .await
        .expect("share");
    assert!(open(&world, &world.admin, file).await.0 < 400);
    assert_eq!(given(&world, &world.admin).await, [(file, false)]);

    let forged = world
        .app
        .post(format!("/files/{file}/open"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("sec-fetch-site", "cross-site")
        .header("content-type", "application/json")
        .json(json!({ "app": PLUGIN }))
        .await;
    assert_eq!(forged.status().as_u16(), 403);
}

#[tokio::test]
async fn a_new_file_comes_from_the_template_and_only_into_a_folder_of_ones_own() {
    let (world, _shelf) = installed().await;
    let folder = root(&world, &world.member).await;
    let body = json!({ "app": PLUGIN, "extension": "docx", "name": "Document" });
    let path = format!("/files/{folder}/new");

    let (status, _) = post(&world, &world.admin, path.clone(), body.clone()).await;
    assert_eq!(status, 404);
    let unknown = json!({ "app": PLUGIN, "extension": "exe", "name": "Document" });
    assert_eq!(
        post(&world, &world.member, path.clone(), unknown).await.0,
        404
    );
    for _ in 0..2 {
        let (status, to) = post(&world, &world.member, path.clone(), body.clone()).await;
        assert!((300..400).contains(&status), "{status} {to}");
    }

    let cloud = world.app.resolve::<Cloud>().await;
    let given = given(&world, &world.member).await;
    let mut names = Vec::new();
    for (node, can_write) in given {
        let entry = cloud
            .files()
            .find(world.member.user.id, node)
            .await
            .expect("file");
        assert!(can_write);
        assert_eq!(entry.node.size, TEMPLATE.len() as i64);
        names.push(entry.name);
    }
    names.sort();
    assert_eq!(names, ["Document (1).docx", "Document.docx"]);
}

#[tokio::test]
async fn the_default_is_the_persons_then_the_administrators_and_a_switched_off_app_is_gone() {
    let (world, _shelf) = installed().await;
    let file = save(&world, &world.member, "a.docx").await;
    let openers = prop(&world, &world.member, "/account/app-files", "openers").await;
    assert_eq!(openers["apps"][0]["id"], PLUGIN);
    assert_eq!(openers["apps"][0]["extensions"], json!(["docx"]));
    assert_eq!(openers["defaults"], json!({}));

    let wanted = json!({ "extension": "docx", "isDefault": true });
    let path = format!("/admin/apps/{PLUGIN}/opens");
    let denied = world
        .app
        .put(path.clone())
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("content-type", "application/json")
        .json(wanted.clone())
        .await;
    assert_eq!(denied.status().as_u16(), 403);
    let (status, _) = world.admin_send("PUT", &path, wanted).await;
    assert!(status < 400, "{status}");
    let openers = prop(&world, &world.member, "/account/app-files", "openers").await;
    assert_eq!(openers["defaults"], json!({ "docx": PLUGIN }));

    let off = json!({ "enabled": false });
    let path = format!("/admin/apps/{PLUGIN}/enabled");
    assert!(world.admin_send("PUT", &path, off).await.0 < 400);
    let openers = prop(&world, &world.member, "/account/app-files", "openers").await;
    assert_eq!(openers, json!({ "apps": [], "defaults": {} }));
    assert_eq!(open(&world, &world.member, file).await.0, 404);
}

#[tokio::test]
async fn only_pages_that_show_files_load_the_apps_that_open_them() {
    let (world, _shelf) = installed().await;
    for path in [
        "/files",
        "/files/home",
        "/files/recent",
        "/account/app-files",
    ] {
        assert!(loads_openers(&world, path).await, "{path}");
    }
    let page = format!("/apps/{PLUGIN}");
    for path in ["/home", "/account", page.as_str()] {
        assert!(!loads_openers(&world, path).await, "{path}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_hears_nothing_offers_an_app_without_the_right_to_files_no_longer_in_time() {
    let (world, _shelf) = installed().await;
    mute(&world.app).await;
    let second = world.database.node(&[]).await;
    let offered = async || {
        let response = second
            .get("/account/app-files")
            .acting_as(&world.member)
            .header("x-acloud-zone", "admin")
            .await;
        response.assert_ok();
        let openers = response.assert_inertia().prop("openers").cloned();
        openers.expect("openers")["apps"] != json!([])
    };
    assert!(offered().await);

    let body = json!({
        "plugin": PLUGIN, "capability": "acloud:platform/files", "granted": false,
    });
    let path = "/admin/plugins/components/grants";
    let (status, body) = world.admin_send("PUT", path, body).await;
    assert_eq!(status, 302, "{body}");

    let since = Instant::now();
    while offered().await {
        assert!(since.elapsed() < WITHDRAWN, "{:?}", since.elapsed());
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
