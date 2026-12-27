use acloud_core::Cloud;
use acloud_core::iam::{Condition, Effect, Principal, RuleFields};
use acloud_core::testing::filing::Put;
use acloud_files::Permissions;
use acloud_files::blobs::BlobStream;
use acloud_files::shares::{Grantee, Terms};
use app::support::Account;
use axum::body::Body;
use axum::http::Request;
use bytes::Bytes;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::World;

const PLUGIN: &str = "opener";
const PAGE: &str = r#"{"name":"Opener","icon":"folder","nav":[]}"#;
const SECTIONS: &str = "[[opens]]\nextensions = [\"xlsx\"]\npath = \"/open/{file}\"\nwrite = true\n\
    [[opens]]\nextensions = [\"docx\"]\npath = \"/open/{file}\"\nwrite = true\n";
const OFFERED: bool = true;
const OPENED: bool = false;
const NOBODYS: i64 = 9_000_000;

fn opener() -> Release {
    let mut release = release(PLUGIN, "1.0.0", Fixture::Opener);
    release.scopes = r#""acloud:platform/files""#;
    release.sections = SECTIONS;
    release.assets.push(("page/page.js", b"export {}".to_vec()));
    release.assets.push(("page/page.json", PAGE.into()));
    release
}

struct Scene {
    world: World,
    cloud: Cloud,
    file: i64,
    _shelf: Shelf,
}

impl Scene {
    async fn new() -> Self {
        let world = World::new().await;
        let shelf = Shelf::open().await;
        shelf.publish(&[opener()]);
        world.subscribe(&shelf).await;
        world.take_offer(PLUGIN).await;
        let cloud = Cloud::clone(&*world.app.resolve::<Cloud>().await);
        let file = save(&cloud, &world.member, "a.docx").await;
        Self {
            world,
            cloud,
            file,
            _shelf: shelf,
        }
    }

    async fn visit(&self, account: &Account, path: &str) -> TestResponse {
        self.world
            .app
            .get(format!("/apps/{PLUGIN}{path}"))
            .acting_as(account)
            .header("x-acloud-zone", "admin")
            .await
    }

    async fn status(&self, account: &Account, path: &str) -> u16 {
        self.visit(account, path).await.status().as_u16()
    }

    async fn shown(&self, account: &Account, path: &str, is_offered: bool) -> Value {
        let response = self.visit(account, path).await;
        response.assert_ok();
        let page = response.assert_inertia();
        page.component("plugins/View");
        let offered = page.prop("unopened").cloned();
        assert_eq!(offered.is_some(), is_offered, "{path}");
        assert_eq!(page.prop("data").is_none(), is_offered, "{path}");
        offered.unwrap_or_default()
    }

    async fn post(&self, account: &Account, site: &str, body: Value) -> (u16, String) {
        let response = self
            .world
            .app
            .post(format!("/files/{}/open", self.file))
            .acting_as(account)
            .header("x-acloud-zone", "admin")
            .header("sec-fetch-site", site)
            .header("content-type", "application/json")
            .json(body)
            .await;
        let to = response.headers().get("location");
        let to = to.and_then(|value| value.to_str().ok()).unwrap_or_default();
        (response.status().as_u16(), to.to_owned())
    }

    async fn given(&self, account: &Account) -> usize {
        let response = self
            .world
            .app
            .get("/account/app-files")
            .acting_as(account)
            .header("x-acloud-zone", "admin")
            .await;
        response.assert_ok();
        let given = response.assert_inertia().prop("given").cloned();
        given.expect("given").as_array().expect("a list").len()
    }

    async fn share_with_admin(&self) {
        let terms = Terms {
            permissions: Permissions::READ,
            expires_at: None,
            password: None,
        };
        let with = Grantee::Person(self.world.admin.user.id);
        self.cloud
            .shares()
            .create(self.world.member.user.id, self.file, with, terms)
            .await
            .expect("share");
    }

    async fn deny_reading(&self, person: i64) {
        let rule = RuleFields {
            name: "No reading".to_owned(),
            description: String::new(),
            effect: Effect::Deny,
            actions: vec!["files.node.read".to_owned()],
            principal: Some(Principal::User(person)),
            scope: None,
            condition: Condition::Always,
            enabled: true,
        };
        let by = self.cloud.by(self.world.admin.user.id);
        self.cloud.iam.create_rule(&by, &rule).await.expect("rule");
    }
}

async fn save(cloud: &Cloud, account: &Account, name: &str) -> i64 {
    let person = account.user.id;
    let root = cloud.files().root(person).await.expect("root").node.id;
    let stream: BlobStream = Box::pin(futures_util::stream::iter([Ok::<_, std::io::Error>(
        Bytes::from_static(b"text"),
    )]));
    let blob = cloud.blobs.store(stream, None, ()).await.expect("blob").0;
    let written = cloud.files().put(person, Put::new(root, name, blob)).await;
    written.expect("file").entry.node.id
}

#[tokio::test]
async fn the_owner_of_a_file_never_opened_is_asked_and_only_the_click_gives_it() {
    let scene = Scene::new().await;
    let (owner, file) = (&scene.world.member, scene.file);
    let link = format!("/open/{file}?at=%5B%22body%22%2C3%5D");

    let offered = scene.shown(owner, &link, OFFERED).await;
    let expected = json!({ "app": PLUGIN, "file": file, "name": "a.docx", "address": link });
    assert_eq!(offered, expected);
    assert_eq!(scene.given(owner).await, 0);
    scene.shown(owner, &link, OFFERED).await;

    let click = json!({ "app": PLUGIN, "always": false, "address": link });
    let (status, to) = scene.post(owner, "same-origin", click).await;
    assert!((300..400).contains(&status), "{status}");
    assert!(to.ends_with(&format!("/apps/{PLUGIN}{link}")), "{to}");
    assert_eq!(scene.given(owner).await, 1);
    scene.shown(owner, &link, OPENED).await;
}

#[tokio::test]
async fn a_colleague_with_a_share_is_asked_and_everybody_else_finds_nothing() {
    let scene = Scene::new().await;
    let colleague = &scene.world.admin;
    let link = format!("/open/{}", scene.file);

    assert_eq!(scene.status(colleague, &link).await, 404);
    let nobodys = format!("/open/{NOBODYS}");
    assert_eq!(scene.status(colleague, &nobodys).await, 404);

    scene.share_with_admin().await;
    scene.shown(colleague, &link, OFFERED).await;
    assert_eq!(scene.given(colleague).await, 0);

    scene.deny_reading(colleague.user.id).await;
    assert_eq!(scene.status(colleague, &link).await, 404);
    scene.shown(&scene.world.member, &link, OFFERED).await;
}

#[tokio::test]
async fn only_a_file_of_a_declared_kind_at_the_declared_address_is_offered() {
    let scene = Scene::new().await;
    let (owner, file) = (&scene.world.member, scene.file);
    let picture = save(&scene.cloud, owner, "a.png").await;
    let root = scene.cloud.files().root(owner.user.id).await;
    let folder = root.expect("root").node.id;

    for path in [
        format!("/open/{picture}"),
        format!("/open/{folder}"),
        format!("/open/0{file}"),
        format!("/open/+{file}"),
        format!("/open/{file}/more"),
        format!("/other/{file}"),
        format!("/{file}"),
    ] {
        assert_eq!(scene.status(owner, &path).await, 404, "{path}");
    }
    let changed = scene
        .world
        .app
        .post(format!("/apps/{PLUGIN}/open/{file}"))
        .acting_as(owner)
        .header("x-acloud-zone", "admin")
        .await;
    assert_eq!(changed.status().as_u16(), 404);
}

#[tokio::test]
async fn an_app_that_leads_to_the_address_itself_gets_nothing() {
    let scene = Scene::new().await;
    let (owner, file) = (&scene.world.member, scene.file);

    let led = scene.visit(owner, &format!("/go/{file}")).await;
    let to = led.headers().get("location").expect("location");
    let to = to.to_str().expect("text").to_owned();
    assert!(to.ends_with(&format!("/apps/{PLUGIN}/open/{file}")), "{to}");
    scene.shown(owner, &format!("/open/{file}"), OFFERED).await;
    assert_eq!(scene.given(owner).await, 0);
}

#[tokio::test]
async fn a_forged_click_gives_nothing_and_the_page_is_never_framed() {
    let scene = Scene::new().await;
    let (owner, file) = (&scene.world.member, scene.file);
    let click = json!({ "app": PLUGIN, "address": format!("/open/{file}") });

    for site in ["cross-site", "same-site"] {
        let (status, _) = scene.post(owner, site, click.clone()).await;
        assert_eq!(status, 403, "{site}");
    }
    for address in [
        format!("/open/{NOBODYS}"),
        format!("/other/{file}"),
        format!("//other.example/open/{file}"),
        format!("/open/{file}/../../admin"),
    ] {
        let click = json!({ "app": PLUGIN, "address": address });
        let (status, _) = scene.post(owner, "same-origin", click).await;
        assert_eq!(status, 404, "{address}");
    }
    assert_eq!(scene.given(owner).await, 0);

    let page = scene.visit(owner, &format!("/open/{file}")).await;
    let policy = page.headers().get("content-security-policy");
    let policy = policy.expect("a policy").to_str().expect("text");
    assert!(policy.contains("frame-ancestors 'none'"), "{policy}");
}

#[tokio::test]
async fn where_files_are_closed_the_address_finds_nothing() {
    let scene = Scene::new().await;
    let (owner, file) = (&scene.world.member, scene.file);
    let link = format!("/open/{file}");
    scene.shown(owner, &link, OFFERED).await;

    let policy = json!({"policies": [{
        "targetKind": "app", "targetId": "files", "minZoneId": "admin", "outsideUi": "lock",
        "maskMetadata": false, "allowCrossZoneWriteOnly": false,
    }]});
    let (status, body) = scene
        .world
        .admin_send("PUT", "/admin/network/policies", policy)
        .await;
    assert!(status < 400, "{status} {body}");
    let outside = scene
        .world
        .app
        .get(format!("/apps/{PLUGIN}{link}"))
        .acting_as(owner)
        .header("x-acloud-zone", "vpn")
        .await;
    assert_eq!(outside.status().as_u16(), 404);
}

#[tokio::test]
async fn the_key_of_an_agent_and_somebody_not_signed_in_are_not_asked() {
    let scene = Scene::new().await;
    let root = scene.cloud.files().root(scene.world.member.user.id).await;
    let folder = root.expect("root").node.id;
    let body = json!({ "name": "Claude", "write": true, "folderIds": [folder], "days": 30 });
    let confirmed = json!({ "identity": { "confirmed": acloud_base::secret::unix_now() } });
    let made = scene
        .world
        .app
        .post("/account/agents")
        .acting_as(&scene.world.member)
        .with_session(confirmed)
        .header("x-acloud-zone", "admin")
        .json(body)
        .await
        .json();
    let secret = made["secret"].as_str().expect("secret");
    let router = app::http::server::router(&scene.world.app, &scene.cloud);

    for (header, value) in [
        ("authorization", format!("Bearer {secret}")),
        ("accept", "text/html".to_owned()),
    ] {
        let path = format!("/apps/{PLUGIN}/open/{}", scene.file);
        let peer: std::net::SocketAddr = "203.0.113.9:50000".parse().expect("peer");
        let request = Request::get(path)
            .header("host", "cloud.test")
            .header("x-acloud-zone", "admin")
            .header(header, value)
            .extension(axum::extract::ConnectInfo(peer))
            .body(Body::empty())
            .expect("request");
        let answer = router.clone().oneshot(request).await.expect("answer");
        let status = answer.status().as_u16();
        assert!(
            matches!(status, 302 | 303 | 401 | 403),
            "{header}: {status}"
        );
    }
    assert_eq!(scene.given(&scene.world.member).await, 0);
}
