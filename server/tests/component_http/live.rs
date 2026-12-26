use std::time::{Duration, Instant};

use acloud_core::BlobStream;
use acloud_core::Cloud;
use acloud_core::access::{ExposurePolicy, OutsideUi, TargetKind};
use acloud_core::files::{Permissions, Put};
use acloud_core::iam::{Condition, Effect, RuleFields};
use acloud_core::shares::{NewGrantee, PasswordChange, ShareTerms};
use acloud_core::testing::holds::hold_servers;
use acloud_core::users::UserUpdate;
use app::support::Account;
use axum::body::{Body, BodyDataStream};
use axum::http::Request;
use bytes::Bytes;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::World;

pub(super) const PLUGIN: &str = "gallery";
const PAGE: &str = r#"{"name":"Gallery","icon":"folder","nav":[]}"#;
const ROOMS: &str = "[[resources]]\nkind = \"note\"\nactions = [\"share\", \"edit\"]\n\
    [[resources]]\nkind = \"draft\"\nactions = [\"share\"]\nlive = \"guarded\"\n";
const PROMISED: Duration = Duration::from_secs(2);

pub(super) struct Editing {
    zone: &'static str,
    pub(super) world: World,
    pub(super) room: String,
    _shelf: Shelf,
    pub(super) node: i64,
    pub(super) digest: String,
    watching: String,
}

pub(super) struct Page {
    pub(super) lines: BodyDataStream,
    pub(super) unread: String,
    pub(super) name: String,
}

fn gallery(fixture: Fixture, scopes: &'static str) -> Release {
    let mut release = release(PLUGIN, "1.0.0", fixture);
    release.scopes = scopes;
    release.sections = ROOMS;
    release.assets.push(("page/page.js", b"export {}".to_vec()));
    release.assets.push(("page/page.json", PAGE.into()));
    release
}

async fn save(world: &World, account: &Account) -> i64 {
    let cloud = world.app.resolve::<Cloud>().await;
    let stream: BlobStream = Box::pin(futures_util::stream::iter([Ok::<_, std::io::Error>(
        Bytes::from("text"),
    )]));
    let blob = cloud.blobs.store(stream, None).await.expect("blob");
    let person = account.user.id;
    let root = cloud.files.root(person).await.expect("root").node.id;
    let written = cloud
        .files
        .put(person, Put::new(root, "letter", blob))
        .await;
    written.expect("file").entry.node.id
}

async fn installed(release: Release) -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[release]);
    world.subscribe(&shelf).await;
    world.take_offer(PLUGIN).await;
    (world, shelf)
}

pub(super) async fn editing() -> Editing {
    let release = gallery(Fixture::Gallery, r#""acloud:platform/files""#);
    editing_of(release).await
}

pub(super) async fn following() -> Editing {
    let scopes = r#""acloud:platform/files", "acloud:platform/live""#;
    editing_of(gallery(Fixture::NewsGallery, scopes)).await
}

async fn editing_of(release: Release) -> Editing {
    let (world, shelf) = installed(release).await;
    let node = save(&world, &world.member).await;
    editing_file(world, shelf, node).await
}

async fn editing_file(world: World, shelf: Shelf, node: i64) -> Editing {
    world
        .app
        .post(format!("/apps/{PLUGIN}/choices"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("content-type", "application/json")
        .json(json!({ "node": node, "write": true }))
        .await
        .assert_status(204);
    let shown = world
        .app
        .get(format!("/apps/{PLUGIN}/{node}"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;
    let page = shown.assert_inertia();
    let watching = page.prop("watching").expect("a stream address")["url"]
        .as_str()
        .expect("an address")
        .to_owned();
    let plugin = page.prop("plugin").expect("the plugin");
    let code = plugin["digest"].as_str().expect("a digest");
    let assets = plugin["assets"].as_str().unwrap_or_default();
    let digest = format!("{code}.{assets}");
    Editing {
        zone: "admin",
        world,
        room: format!("file/{node}"),
        _shelf: shelf,
        node,
        digest,
        watching,
    }
}

impl Editing {
    pub(super) async fn open(&self, router: &axum::Router) -> Page {
        let mut request = Request::builder()
            .uri(&self.watching)
            .header("x-acloud-zone", self.zone)
            .body(Body::empty())
            .expect("a request");
        laravel_http::auth::RequestUser::insert(
            request.extensions_mut(),
            self.world.member.clone(),
        );
        let response = router.clone().oneshot(request).await.expect("a response");
        assert_eq!(response.status(), 200);
        let mut page = Page {
            lines: response.into_body().into_data_stream(),
            unread: String::new(),
            name: String::new(),
        };
        page.name = page.event("hello").await;
        page
    }

    pub(super) async fn post(&self, action: &str, body: Value) -> (u16, Value) {
        let room = &self.room;
        let response = self
            .world
            .app
            .post(format!("/apps/{PLUGIN}/live/{room}/{action}"))
            .acting_as(&self.world.member)
            .header("x-acloud-zone", "admin")
            .header("content-type", "application/json")
            .header("accept", "application/json")
            .json(body)
            .await;
        let status = response.status().as_u16();
        let value = serde_json::from_str(&response.text()).unwrap_or_default();
        (status, value)
    }

    pub(super) async fn join(&self, page: &mut Page) -> String {
        let body = json!({ "stream": page.name, "digest": self.digest, "after": null });
        let (status, answer) = self.post("join", body).await;
        assert_eq!(status, 200, "{answer}");
        let joined = page.message("joined").await;
        assert_eq!(joined["write"], true);
        answer["member"].as_str().expect("a member").to_owned()
    }

    pub(super) async fn type_in(&self, member: &str, after: i64, text: &str) -> Value {
        let batch = format!("{member}-{after}-{text}");
        let body = json!({ "member": member, "after": after, "batch": batch, "ops": [text] });
        let (status, answer) = self.post("ops", body).await;
        assert_eq!(status, 200, "{answer}");
        answer
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_instances_share_a_room_and_lost_access_closes_it() {
    let editing = editing().await;
    let other = editing.world.database.process().await.into_router();
    let mut page = editing.open(&other).await;
    let member = editing.join(&mut page).await;

    assert_eq!(editing.type_in(&member, 0, "a").await["outcome"], "stored");
    let heard = page.message("ops").await;
    assert_eq!(heard["ops"][0]["data"], "a");
    assert_eq!(editing.type_in(&member, 0, "b").await["outcome"], "behind");
    let signal = json!({ "member": member, "data": "ping" });
    assert_eq!(editing.post("signal", signal).await.0, 204);

    let node = editing.node;
    editing
        .world
        .app
        .delete(format!("/account/app-files/{PLUGIN}/{node}"))
        .acting_as(&editing.world.member)
        .header("x-acloud-zone", "admin")
        .await;
    let since = Instant::now();
    let closed = page.message("closed").await;
    assert_eq!(closed["reason"], "revoked");
    assert!(since.elapsed() < PROMISED, "{:?}", since.elapsed());
    let body = json!({ "member": member, "after": 1, "batch": "late", "ops": ["c"] });
    assert_eq!(editing.post("ops", body).await.0, 403);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement"]
async fn measure_twenty_members() {
    const MEMBERS: usize = 20;
    const BATCHES: i64 = 100;
    let editing = editing().await;
    let other = editing.world.database.process().await.into_router();
    let mut pages = Vec::new();
    let mut members = Vec::new();
    for _ in 0..MEMBERS {
        let mut page = editing.open(&other).await;
        members.push(editing.join(&mut page).await);
        pages.push(page);
    }
    let started = Instant::now();
    let mut waits = Vec::new();
    for after in 0..BATCHES {
        let sent = Instant::now();
        let writer = &members[usize::try_from(after).unwrap_or(0) % MEMBERS];
        editing.type_in(writer, after, "x").await;
        for page in &mut pages {
            page.message("ops").await;
        }
        waits.push(sent.elapsed());
    }
    let all = started.elapsed();
    waits.sort();
    let at = |share: usize| waits[waits.len() * share / 100];
    println!(
        "{MEMBERS} members, {BATCHES} batches in {all:?}; to the last member median {:?}, p95 {:?}",
        at(50),
        at(95)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disabled_person_stops_receiving_at_once() {
    let editing = editing().await;
    let other = editing.world.database.process().await.into_router();
    let mut page = editing.open(&other).await;
    let member = editing.join(&mut page).await;

    let cloud = editing.world.app.resolve::<Cloud>().await;
    let user = &editing.world.member.user;
    let update = UserUpdate {
        display_name: user.display_name.clone(),
        email: user.email.clone(),
        is_admin: user.is_admin,
        is_disabled: true,
        quota_bytes: user.quota_bytes,
    };
    cloud
        .users
        .update(user.id, &update)
        .await
        .expect("disabled");

    let since = Instant::now();
    assert_eq!(page.message("closed").await["reason"], "revoked");
    assert!(since.elapsed() < PROMISED, "{:?}", since.elapsed());
    let body = json!({ "member": member, "after": 0, "batch": "late", "ops": ["c"] });
    assert_ne!(editing.post("ops", body).await.0, 200);
}

fn terms(permissions: Permissions) -> ShareTerms {
    ShareTerms {
        permissions,
        expires_at: None,
        password: PasswordChange::Keep,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_share_turned_to_viewing_makes_the_room_read_only_and_back() {
    let (world, shelf) = installed(gallery(Fixture::Gallery, r#""acloud:platform/files""#)).await;
    let owner = world.admin.user.id;
    let node = save(&world, &world.admin).await;
    let cloud = world.app.resolve::<Cloud>().await;
    let with = NewGrantee::User(world.member.user.id);
    let share = cloud
        .shares
        .create(owner, node, with, terms(Permissions::EDITOR))
        .await
        .expect("a share");
    let editing = editing_file(world, shelf, node).await;
    let other = editing.world.database.process().await.into_router();
    let mut page = editing.open(&other).await;
    editing.join(&mut page).await;

    for (permissions, write) in [(Permissions::VIEWER, false), (Permissions::EDITOR, true)] {
        let changed = cloud
            .shares
            .update(owner, share.id, terms(permissions))
            .await;
        changed.expect("a changed share");
        let since = Instant::now();
        assert_eq!(page.message("rights").await["write"], write);
        assert!(since.elapsed() < PROMISED, "{:?}", since.elapsed());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn losing_access_to_the_app_closes_its_rooms() {
    let mut editing = editing().await;
    editing.zone = "vpn";
    let other = editing.world.database.process().await.into_router();
    let mut page = editing.open(&other).await;
    editing.join(&mut page).await;

    let cloud = editing.world.app.resolve::<Cloud>().await;
    let only_admins = ExposurePolicy {
        target_kind: TargetKind::Plugin,
        target_id: PLUGIN.to_owned(),
        min_zone_id: "admin".to_owned(),
        outside_ui: OutsideUi::Hide,
        mask_metadata: false,
        allow_cross_zone_write_only: false,
    };
    cloud
        .access
        .save_policies(&[only_admins])
        .await
        .expect("a policy");

    let since = Instant::now();
    assert_eq!(page.message("closed").await["reason"], "revoked");
    assert!(since.elapsed() < PROMISED, "{:?}", since.elapsed());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_against_reading_closes_the_room_of_an_open_file() {
    let editing = editing().await;
    let other = editing.world.database.process().await.into_router();
    let mut page = editing.open(&other).await;
    let member = editing.join(&mut page).await;
    let cloud = editing.world.app.resolve::<Cloud>().await;
    let admin = editing.world.admin.user.id;
    let rule = no_reading();
    cloud.iam.create_rule(admin, &rule).await.expect("a rule");

    let since = Instant::now();
    assert_eq!(page.message("closed").await["reason"], "revoked");
    assert!(since.elapsed() < PROMISED, "{:?}", since.elapsed());
    let body = json!({ "member": member, "after": 0, "batch": "late", "ops": ["c"] });
    assert_eq!(editing.post("ops", body).await.0, 403);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_closes_the_room_even_before_the_other_server_has_its_new_lease() {
    let editing = editing().await;
    let other = editing.world.database.process().await.into_router();
    let mut page = editing.open(&other).await;
    editing.join(&mut page).await;
    let cloud = editing.world.app.resolve::<Cloud>().await;
    let admin = editing.world.admin.user.id;
    let held = hold_servers(&cloud.db).await.expect("held leases");

    let since = Instant::now();
    let iam = cloud.iam.clone();
    let adding = tokio::spawn(async move { iam.create_rule(admin, &no_reading()).await });

    assert_eq!(page.message("closed").await["reason"], "revoked");
    assert!(since.elapsed() < PROMISED, "{:?}", since.elapsed());
    held.rollback().await.expect("released");
    drop(adding.await.expect("the rule was added"));
}

fn no_reading() -> RuleFields {
    RuleFields {
        name: "No reading".to_owned(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".to_owned()],
        principal: None,
        scope: None,
        condition: Condition::Always,
        enabled: true,
    }
}
