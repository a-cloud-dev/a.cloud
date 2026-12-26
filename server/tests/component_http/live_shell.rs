use acloud_core::iam::By;
use std::time::Duration;

use acloud_core::Cloud;
use acloud_rights::zones::{ExposurePolicy, OutsideUi, TargetKind};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::live::{Editing, following};

const QUIET: Duration = Duration::from_millis(600);
const SOON: Duration = Duration::from_secs(5);
const RINGS: &str = "/apps/gallery/touch/1";

async fn version(editing: &Editing) -> String {
    let first = editing
        .world
        .app
        .get("/apps/gallery")
        .acting_as(&editing.world.member)
        .header("x-acloud-zone", "admin")
        .await;
    let page = first.assert_inertia();
    serde_json::to_value(page.page()).unwrap_or_default()["version"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

async fn reload(editing: &Editing, zone: &str, only: &str) -> (u16, Value) {
    reload_from(editing, zone, only, &editing.digest).await
}

async fn reload_from(editing: &Editing, zone: &str, only: &str, edition: &str) -> (u16, Value) {
    let response = editing
        .world
        .app
        .get(RINGS)
        .acting_as(&editing.world.member)
        .header("x-acloud-zone", zone)
        .header("x-inertia", "true")
        .header("x-inertia-version", version(editing).await)
        .header("x-inertia-partial-component", "plugins/View")
        .header("x-inertia-partial-data", only)
        .header("x-plugin-edition", edition)
        .await;
    let status = response.status().as_u16();
    let page: Value = serde_json::from_str(&response.text()).unwrap_or_default();
    (status, page["props"].clone())
}

#[tokio::test(flavor = "multi_thread")]
async fn what_only_the_shell_asks_for_does_not_run_the_app() {
    let editing = following().await;
    let router = editing.world.database.process().await.into_router();
    let mut page = editing.open(&router).await;
    assert!(
        page.loads_again(SOON).await,
        "a new server cannot know what was missed"
    );

    let (status, props) = reload(&editing, "admin", "notifications").await;
    assert_eq!(
        (status, &props["notifications"]["unread"]),
        (200, &0.into())
    );
    assert!(!page.loads_again(QUIET).await, "the app ran");

    for only in ["data", "data.notes", "files", "notifications,watching"] {
        let (status, props) = reload(&editing, "admin", only).await;
        assert_eq!(status, 200, "{only}");
        assert_eq!(props["view"], "gallery", "{only}");
        assert!(page.loads_again(SOON).await, "{only}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_of_an_older_edition_gets_everything_whatever_it_asks_for() {
    let editing = following().await;
    let (_, whole) = reload(&editing, "admin", "data").await;
    assert_eq!(whole["data"]["only"], json!([]));

    let (_, part) = reload(&editing, "admin", "data.only").await;
    assert_eq!(part["data"]["only"], json!(["only"]));
    for only in ["data.only", "data.nothing", "notifications"] {
        let (status, props) = reload_from(&editing, "admin", only, "before.before").await;
        assert_eq!(status, 200, "{only}");
        assert_eq!(props["data"], whole["data"], "{only}");
        assert_eq!(props["plugin"]["id"], "gallery", "{only}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_shell_learns_nothing_on_the_page_of_an_app_that_is_closed() {
    let editing = following().await;
    assert_eq!(reload(&editing, "vpn", "notifications").await.0, 200);
    let cloud = editing.world.app.resolve::<Cloud>().await;
    let only_admins = ExposurePolicy {
        target_kind: TargetKind::Plugin,
        target_id: "gallery".to_owned(),
        min_zone_id: "admin".to_owned(),
        outside_ui: OutsideUi::Hide,
        mask_metadata: false,
        allow_cross_zone_write_only: false,
    };
    let saved = cloud
        .access
        .save_policies(&By::System("test"), &[only_admins])
        .await;
    saved.expect("a policy");

    let (closed, props) = reload(&editing, "vpn", "notifications").await;
    assert!(closed >= 400, "{closed}");
    assert_eq!(props["notifications"], Value::Null);
}
