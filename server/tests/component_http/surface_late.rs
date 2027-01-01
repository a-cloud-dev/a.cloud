use std::time::{Duration, Instant};

use acloud_apps::EARLIER_EDITION_SECONDS;
use acloud_base::rights::WITHDRAWN_WITHIN;
use acloud_core::Cloud;
use acloud_core::testing::aging::age_earlier_editions;
use laravel::Application;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::store_world::{REGISTRY, Shelf};
use crate::component_http::surface::{
    Edition, PLUGIN, bundle_of, document_of, folder_of, installed, take,
};
use crate::component_http::world::World;

const SIX_DAYS: i64 = 6 * 24 * 60 * 60;

struct OpenPage {
    world: World,
    shelf: Shelf,
    late: Vec<String>,
}

impl OpenPage {
    async fn of_the_edition_before() -> Self {
        let (world, shelf, first) = installed().await;
        let folder = folder_of(&world, &first).await;
        take(&world, &shelf, "0.2.0").await;
        Self {
            world,
            shelf,
            late: asked_late(&first, &folder),
        }
    }

    async fn left_open_for(&self, seconds: i64) {
        let cloud = self.world.app.resolve::<Cloud>().await;
        age_earlier_editions(&cloud.owner, seconds)
            .await
            .expect("time passes");
    }

    async fn answers(&self, server: &Application) -> Vec<u16> {
        let mut answers = Vec::new();
        for path in &self.late {
            let request = server.get(path).acting_as(&self.world.member);
            let answer = request.header("x-acloud-zone", "admin").await;
            answers.push(answer.status().as_u16());
        }
        answers
    }

    async fn ends_everywhere_after(&self, method: &str, path: &str, body: Value) {
        let other = self.world.database.process().await;
        self.left_open_for(SIX_DAYS).await;
        for server in [&self.world.app, &other] {
            assert_eq!(self.answers(server).await, [200; 4]);
        }

        let (status, said) = self.world.admin_send(method, path, body).await;
        let since = Instant::now();
        assert_eq!(status, 302, "{said}");

        for server in [&self.world.app, &other] {
            while self.answers(server).await != [404; 4] {
                assert!(since.elapsed() < WITHDRAWN_WITHIN, "still served");
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
        app::testing::stop_component_runtime(&other)
            .await
            .expect("stop the other server");
    }
}

fn asked_late(edition: &Edition, folder: &str) -> Vec<String> {
    vec![
        format!("{folder}/later.js"),
        format!("/plugin-surface/{PLUGIN}/{}/files/later.js", edition.assets),
        document_of(edition),
        bundle_of(edition),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_that_is_open_for_days_still_gets_the_files_it_asks_for_late() {
    let page = OpenPage::of_the_edition_before().await;

    page.left_open_for(SIX_DAYS).await;
    assert_eq!(page.answers(&page.world.app).await, [200; 4]);

    page.left_open_for(EARLIER_EDITION_SECONDS - SIX_DAYS).await;
    assert_eq!(page.answers(&page.world.app).await, [404; 4]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_days_old_edition_ends_when_the_app_is_switched_off() {
    let page = OpenPage::of_the_edition_before().await;
    let path = format!("/admin/apps/{PLUGIN}/enabled");
    page.ends_everywhere_after("PUT", &path, json!({"enabled": false}))
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_days_old_edition_ends_with_an_emergency_stop() {
    let page = OpenPage::of_the_edition_before().await;
    let path = format!("/admin/apps/{PLUGIN}/emergency");
    let stop = json!({"reason": "sends to wrong people", "withdraw": {"kind": "app"}});
    page.ends_everywhere_after("POST", &path, stop).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_days_old_edition_ends_when_its_maker_is_no_longer_trusted() {
    let page = OpenPage::of_the_edition_before().await;
    let path = format!("/admin/store/registries/{REGISTRY}/component-trust");
    page.ends_everywhere_after("PUT", &path, json!({"trusted": false}))
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_days_old_edition_ends_when_its_registry_stops_that_version() {
    let page = OpenPage::of_the_edition_before().await;
    let stop = json!({
        "id": PLUGIN, "versions": ["0.1.0"], "action": "stop",
        "reason": { "en": "It loses entries." },
    });
    page.shelf.announce(&[("withdrawn", json!([stop]))]);
    let path = format!("/admin/store/registries/{REGISTRY}/sync");
    page.ends_everywhere_after("POST", &path, json!({})).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_days_old_edition_ends_when_the_app_is_uninstalled() {
    let page = OpenPage::of_the_edition_before().await;
    let off = format!("/admin/apps/{PLUGIN}/enabled");
    let path = format!("/admin/apps/{PLUGIN}");
    let world = &page.world;
    page.left_open_for(SIX_DAYS).await;
    assert_eq!(page.answers(&world.app).await, [200; 4]);

    let since = Instant::now();
    for (method, path, body) in [
        ("PUT", &off, json!({"enabled": false})),
        ("DELETE", &path, json!({})),
    ] {
        let (status, said) = world.admin_send(method, path, body).await;
        assert_eq!(status, 302, "{said}");
    }

    assert_eq!(page.answers(&world.app).await, [404; 4]);
    assert!(since.elapsed() < WITHDRAWN_WITHIN, "{:?}", since.elapsed());
}
