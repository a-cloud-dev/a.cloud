#![expect(clippy::expect_used)]

use crate::backup_cli;
use crate::support;
use acloud_base::Ask;
use acloud_base::audit::search;
use acloud_core::iam::By;
use std::time::Duration;

use acloud_base::audit::Filter;
use acloud_core::testing::filing::{Condition, Put};
use acloud_core::{CHANNEL_PLUGINS_CHANGED, Cloud};
use acloud_rights::zones::{
    AccessDecision, ExposurePolicy, NetworkZone, OutsideUi, TargetKind, files_decision,
    trust_in_zone,
};
use app::support::Account;
use bytes::Bytes;
use futures_util::stream;
use laravel::testing::prelude::*;

fn zone_app() -> Application {
    app::testing::configure()
        .with_envs([("ACLOUD_TRUST_ZONE_HEADER", "true")])
        .with_services(|services| {
            services.singleton(async |app| {
                support::isolated_cloud(app.config().section::<app::config::CloudConfig>()).await
            });
        })
        .create()
}

async fn seed_secret_file(app: &Application, owner: &Account) -> i64 {
    let cloud = app.resolve::<Cloud>().await;
    let home = cloud
        .files()
        .root(owner.user.id)
        .await
        .expect("alice root folder");
    let body = Bytes::from_static(b"top secret quarterly contract");
    let stored = cloud
        .blobs
        .store(
            stream::iter([Ok::<Bytes, std::io::Error>(body)]),
            Some(1024 * 1024),
            (),
        )
        .await
        .expect("store blob")
        .0;
    let mut put = Put::new(home.node.id, "SecretContract.txt".to_owned(), stored);
    put.condition = Condition::MustNotExist;
    cloud
        .files()
        .put(owner.user.id, put)
        .await
        .expect("create file")
        .entry
        .node
        .id
}

async fn configure_vpn_files_policy(app: &Application, admin: &Account) {
    app.put("/admin/network/zones")
        .acting_as(admin).with_session(crate::support::confirmed())
        .header("x-acloud-zone", "admin")
        .json(json!({
            "zones": [
                { "id": "public", "label": "Public", "rank": 0, "cidrs": [], "proxyHeaderValue": "public" },
                { "id": "vpn", "label": "Corporate VPN", "rank": 10, "cidrs": ["10.8.0.0/16"], "proxyHeaderValue": "vpn" },
                { "id": "admin", "label": "Admin", "rank": 20, "cidrs": ["10.9.0.0/24"], "proxyHeaderValue": "admin" }
            ]
        }))
        .await
        .assert_redirect();

    app.put("/admin/network/policies")
        .acting_as(admin)
        .with_session(crate::support::confirmed())
        .header("x-acloud-zone", "admin")
        .json(json!({
            "policies": [
                {
                    "targetKind": "app",
                    "targetId": "files",
                    "minZoneId": "vpn",
                    "outsideUi": "lock",
                    "maskMetadata": true,
                    "allowCrossZoneWriteOnly": false
                }
            ]
        }))
        .await
        .assert_redirect();
}

async fn assert_zone_blocked(app: &Application, alice: &Account, path: String) {
    let err: acloud_api::ZoneRestrictedError = serde_json::from_value(
        app.get(path)
            .acting_as(alice)
            .header("x-acloud-zone", "public")
            .await
            .assert_forbidden()
            .json(),
    )
    .expect("zone restricted error");
    assert_eq!(err.code, "zone_restricted");
    assert_eq!(err.target, "files");
    assert_eq!(err.required_zone, "vpn");
    assert_eq!(err.zone_label, "Corporate VPN");
}

#[laravel::test(app = zone_app)]
async fn admin_network_page_enforces_rbac_and_exposes_topology(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let member = support::member(&app, "alice", false).await;

    app.get("/admin/network")
        .acting_as(&member)
        .await
        .assert_forbidden();

    let response = app.get("/admin/network").acting_as(&admin).await;
    response.assert_ok();
    let page = response.assert_inertia();
    page.component("admin/Network");
    assert_eq!(page.prop("network.blobBackend"), Some(&json!("local_fs")));
    assert_eq!(
        page.prop("network.eventBus"),
        Some(&json!("pg_listen_notify"))
    );
}

#[laravel::test(app = zone_app)]
async fn an_administrator_names_networks_apps_never_connect_to(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let member = support::member(&app, "alice", false).await;
    let send = async |account: &Account, refused: serde_json::Value| {
        app.put("/admin/network/refused")
            .json(json!({ "refused": refused }))
            .header("accept", support::VISIT)
            .from("/admin/network")
            .acting_as(account)
            .with_session(crate::support::confirmed())
            .await
    };

    send(&member, json!([])).await.assert_forbidden();
    let refused = send(&admin, json!(["my network"])).await;
    refused
        .assert_redirect_back_with_errors(&["refused"])
        .assert_session_missing_input("refused");
    let errors = app.get("/admin/network").acting_as(&admin).await.text();
    assert!(!errors.contains("my network"), "{errors}");
    let saved = send(&admin, json!(["203.0.113.7/24", "2001:db8::1"])).await;
    saved.assert_redirect_back_without_errors();

    let response = app.get("/admin/network").acting_as(&admin).await;
    let page = response.assert_inertia();
    let expected = json!(["203.0.113.0/24", "2001:db8::1/128"]);
    assert_eq!(page.prop("network.refused"), Some(&expected));
}

#[laravel::test(app = zone_app)]
async fn saving_that_would_shut_the_administrator_out_is_refused(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    configure_vpn_files_policy(&app, &admin).await;
    let policy = json!({ "policies": [{
        "targetKind": "app", "targetId": "admin", "minZoneId": "admin", "outsideUi": "lock",
        "maskMetadata": false, "allowCrossZoneWriteOnly": false
    }] });

    let refused = app
        .put("/admin/network/policies")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .header("x-acloud-zone", "vpn")
        .from("/admin/network")
        .json(policy)
        .header("accept", support::VISIT)
        .await;

    refused.assert_redirect_back_with_errors(&["policies"]);
    let cloud = app.resolve::<Cloud>().await;
    let kept = cloud.access.current().await.expect("zones");
    assert_eq!(kept.policies.len(), 1);
}

#[laravel::test(app = zone_app)]
async fn a_header_counts_only_when_the_saving_request_carries_it(app: Application) {
    let admin = support::member(&app, "admin", true).await;
    let policy = json!({ "policies": [{
        "targetKind": "app", "targetId": "files", "minZoneId": "vpn", "outsideUi": "lock",
        "maskMetadata": false, "allowCrossZoneWriteOnly": false
    }] });

    let refused = app
        .put("/admin/network/policies")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/network")
        .json(policy)
        .header("accept", support::VISIT)
        .await;

    refused.assert_redirect_back_with_errors(&["policies"]);
}

async fn search_as(app: &Application, user: &Account, zone: &str) -> acloud_api::SearchAnswer {
    serde_json::from_value(
        app.get("/search?q=SecretContract&longer=true")
            .acting_as(user)
            .header("x-acloud-zone", zone)
            .header("accept", "application/json")
            .await
            .assert_ok()
            .json(),
    )
    .expect("search answer")
}

async fn assert_home_locked_on_clearweb(app: &Application, alice: &Account) {
    let home_res = app
        .get("/home")
        .acting_as(alice)
        .header("x-acloud-zone", "public")
        .await;
    home_res.assert_ok();
    let home_page = home_res.assert_inertia();
    assert_eq!(home_page.prop("access.zone.id"), Some(&json!("public")));
    assert_eq!(
        home_page.prop("access.apps.files.state"),
        Some(&json!("locked"))
    );
}

#[laravel::test(app = zone_app)]
async fn clearweb_gets_403_zone_restricted_on_drive_download_thumbnail_and_zero_search_hits(
    app: Application,
) {
    let admin = support::member(&app, "admin", true).await;
    let alice = support::member(&app, "alice", false).await;
    let file_id = seed_secret_file(&app, &alice).await;
    configure_vpn_files_policy(&app, &admin).await;

    assert_zone_blocked(&app, &alice, format!("/files/{file_id}/content")).await;
    assert_zone_blocked(&app, &alice, format!("/files/{file_id}/thumbnail")).await;

    let search_public = search_as(&app, &alice, "public").await;
    assert!(search_public.files.is_empty());
    assert!(
        search_public
            .groups
            .iter()
            .all(|group| group.kind != acloud_api::SearchKind::File)
    );
    assert_home_locked_on_clearweb(&app, &alice).await;

    app.get(format!("/files/{file_id}/content"))
        .acting_as(&alice)
        .header("x-acloud-zone", "vpn")
        .await
        .assert_ok();

    let search_vpn = search_as(&app, &alice, "vpn").await;
    assert_eq!(search_vpn.files.len(), 1);
    assert_eq!(search_vpn.files[0].name, "SecretContract.txt");
}

#[laravel::test(app = zone_app)]
async fn event_bus_pg_listen_notify_delivers_live_events(app: Application) {
    let cloud = app.resolve::<Cloud>().await;
    let mut rx = cloud
        .events
        .subscribe(CHANNEL_PLUGINS_CHANGED)
        .await
        .expect("subscribe to event bus");

    cloud
        .events
        .publish(CHANNEL_PLUGINS_CHANGED, "paperless-ngx@1.0.0")
        .await
        .expect("publish event");

    let received = tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await
        .expect("timed out waiting for event")
        .expect("event envelope");
    assert_eq!(received.channel, CHANNEL_PLUGINS_CHANGED);
    assert_eq!(received.payload, "paperless-ngx@1.0.0");
    assert_eq!(received.origin, cloud.events.origin());
}

fn network(id: &str, rank: i32) -> NetworkZone {
    NetworkZone {
        id: id.to_owned(),
        label: id.to_owned(),
        rank,
        cidrs: Vec::new(),
        proxy_header_value: id.to_owned(),
    }
}

async fn is_open_to_the_public(cloud: &Cloud) -> bool {
    let zones = cloud.access.current().await.expect("zones");
    let trust = trust_in_zone(&zones, "public");
    files_decision(&zones, &trust) == AccessDecision::Allowed
}

#[tokio::test]
async fn the_console_opens_an_app_that_a_zone_closed_and_the_audit_says_so() {
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let database = support::empty_database(&base).await.expect("database");
    let data = tempfile::tempdir().expect("data directory");
    let cloud = backup_cli::open(&database, data.path()).await;
    cloud
        .access
        .save_zones(
            &By::System("test"),
            &[network("public", 0), network("vpn", 10)],
        )
        .await
        .expect("zones");
    let files_in_the_vpn = ExposurePolicy {
        target_kind: TargetKind::App,
        target_id: "files".to_owned(),
        min_zone_id: "vpn".to_owned(),
        outside_ui: OutsideUi::Lock,
        mask_metadata: false,
        allow_cross_zone_write_only: false,
    };
    cloud
        .access
        .save_policies(&By::System("test"), &[files_in_the_vpn])
        .await
        .expect("policy");
    assert!(!is_open_to_the_public(&cloud).await);

    assert!(backup_cli::run(&database, data.path(), &["network:open"]));

    assert!(is_open_to_the_public(&cloud).await);
    let opened = Filter {
        action: Some("admin.network.open".to_owned()),
        ..Default::default()
    };
    let rows = search(
        &mut cloud.base.connection().await.expect("connection"),
        &opened,
        &Ask::first(5),
    )
    .await
    .expect("audit")
    .items;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].actor_name, "console");
    assert_eq!(rows[0].outcome, "ok");
}
