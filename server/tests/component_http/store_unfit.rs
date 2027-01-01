use acloud_apps::{
    ArtifactRef, Bundle, ComponentArtifact, ComponentInstall, ComponentPage, ComponentStaging,
    Cutover, DEFAULT_COMPONENT_SCOPE, Expected, To, Which, switch,
};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, release};
use crate::component_http::world::{World, package};

const ASKS_LIVE: &str = "[capabilities]\nscopes = [\"acloud:platform/live\"]\n";

fn asker() -> Release {
    Release {
        scopes: "",
        sections: "[peers]\noptional = [\"diary\"]\n",
        ..release("asker", "1.0.0", Fixture::Asker)
    }
}

fn other() -> Release {
    Release {
        scopes: "",
        ..release("other", "1.0.0", Fixture::Gallery)
    }
}

async fn ask(world: &World) -> (u16, String) {
    let response = world
        .app
        .get("/plugins/asker/api/today")
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;
    (response.status().as_u16(), response.text())
}

async fn staged(world: &World, version: &str, fixture: Fixture, asks: &str) -> String {
    let built = package("diary", version, fixture, asks, &[]);
    let (status, body) = world.submit("diary", version, &built).await;
    assert_eq!(status, 200, "{body}");
    let desired = "/admin/plugins/diary/component-desired";
    let enabled = json!({ "enabled": true });
    assert_eq!(world.admin_send("PUT", desired, enabled).await.0, 302);
    acloud_plugins::sha256_hex(&built)
}

async fn installed_before_the_server_was_updated(world: &World) -> String {
    staged(world, "1.0.0", Fixture::DatedDiary, ASKS_LIVE).await
}

async fn served(world: &World) -> Vec<ArtifactRef> {
    let cloud = world.app.resolve::<Cloud>().await;
    let found = acloud_apps::generation(
        &mut cloud.connection().await.expect("read"),
        DEFAULT_COMPONENT_SCOPE,
        Which::Active,
    )
    .await
    .expect("read");
    found.expect("a generation").graph.order
}

async fn activate_unchecked(world: &World, digest: &str) {
    let cloud = world.app.resolve::<Cloud>().await;
    let mut artifacts = served(world).await;
    artifacts.retain(|artifact| artifact.plugin != "diary");
    artifacts.push(ArtifactRef::new("diary", digest));
    let mut tx = cloud.base.begin();
    let by = By::System("test");
    let to = To::Releases(&artifacts);
    switch(
        &mut tx,
        DEFAULT_COMPONENT_SCOPE,
        to,
        Expected::Current,
        Cutover::default(),
        &by,
    )
    .await
    .expect("an activation from before");
    tx.commit().await.expect("kept");
}

async fn installed_with_a_page(world: &World, digest: &str) {
    let cloud = world.app.resolve::<Cloud>().await;
    let inventory = acloud_apps::releases(&mut cloud.connection().await.expect("read"))
        .await
        .expect("read");
    let stored = inventory
        .iter()
        .find(|one| one.digest == digest)
        .expect("staged");
    let page = ComponentPage {
        manifest: json!({ "name": "Diary", "icon": "folder", "nav": [] }),
        bundle: Bundle {
            plain: b"export {}".to_vec(),
            ..Bundle::default()
        },
        bundle_digest: acloud_plugins::sha256_hex(b"export {}"),
        assets_digest: None,
        assets: Vec::new(),
    };
    let install = ComponentInstall {
        scope: DEFAULT_COMPONENT_SCOPE,
        staging: ComponentStaging {
            artifact: ComponentArtifact {
                plugin_id: "diary",
                version: &stored.version,
                digest,
                blob_hash: "",
                authority: &stored.authority,
            },
            manifest: &stored.manifest,
            imports: &stored.imports,
            exports: &stored.exports,
            migrations: &[],
            files: &[],
            registry_id: stored.registry_id.as_deref(),
            author: None,
        },
        capabilities: &[],
        connections: &[],
        subscriptions: None,
        artwork: None,
        page: Some(&page),
        expected_revision: world.revision().await,
        cutover: Cutover::default(),
        turn_on: true,
    };
    let plan = acloud_apps::plan(&cloud.base, &install, &By::System("test")).await;
    let plan = plan.expect("a plan from before");
    let installed = committed(&cloud, async |tx| {
        acloud_apps::install(tx, &install, &plan, &By::System("test")).await
    })
    .await;
    let _ = installed.expect("an installation from before");
}

async fn app_page(world: &World, id: &str) -> Value {
    let path = format!("/admin/apps/{id}");
    world.page(&path, "admin/App", "app").await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_app_that_no_longer_fits_is_left_out_and_the_others_run_on() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[asker(), other()]);
    world.subscribe(&shelf).await;
    world.take_offer("asker").await;
    let digest = installed_before_the_server_was_updated(&world).await;
    activate_unchecked(&world, &digest).await;

    world.take_offer("other").await;

    let unavailable = "no diary: Failure::Unavailable".to_owned();
    assert_eq!(ask(&world).await, (200, unavailable));
    assert_eq!(app_page(&world, "diary").await["card"]["needsUpdate"], true);
    let view = world.page("/store?section=installed", "store/Store", "view");
    let view = view.await;
    let cards = view["apps"].as_array().expect("apps");
    for card in cards {
        assert_eq!(card["needsUpdate"], card["id"] == "diary", "{card}");
    }
    assert_eq!(
        app_page(&world, "other").await["card"]["needsUpdate"],
        false
    );

    let off = json!({ "enabled": false });
    let (status, body) = world
        .admin_send("PUT", "/admin/apps/diary/enabled", off)
        .await;
    assert_eq!(status, 302, "{body}");
    let on = json!({ "enabled": true });
    let (status, body) = world
        .admin_send("PUT", "/admin/apps/diary/enabled", on)
        .await;
    assert_eq!(status, 302, "{body}");

    let fitting = staged(&world, "1.1.0", Fixture::Diary, "").await;
    let mut artifacts = served(&world).await;
    let asking = artifacts
        .iter()
        .find(|artifact| artifact.plugin == "asker")
        .expect("the asker")
        .digest
        .clone();
    artifacts.retain(|artifact| artifact.plugin != "diary");
    artifacts.push(ArtifactRef::new("diary", &fitting));
    let dates = "plugin:diary/dates@1.0.0";
    world
        .approval(("asker", &asking), dates, ("diary", &fitting), true)
        .await;
    let artifacts: Vec<Value> = artifacts
        .iter()
        .map(|one| json!({ "plugin": one.plugin, "digest": one.digest }))
        .collect();
    let body = json!({ "artifacts": artifacts, "expectedRevision": world.revision().await });
    let (status, answer) = world
        .admin_send("POST", "/admin/plugins/components/activate", body)
        .await;
    assert_eq!(status, 302, "{answer}");

    assert_eq!(
        app_page(&world, "diary").await["card"]["needsUpdate"],
        false
    );
    assert_eq!(ask(&world).await, (200, "diary says 5".to_owned()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_app_that_does_not_fit_is_refused_by_name() {
    let world = World::new().await;
    let digest = installed_before_the_server_was_updated(&world).await;
    let body = json!({
        "artifacts": [{ "plugin": "diary", "digest": digest }],
        "expectedRevision": world.revision().await,
    });

    let (status, answer) = world
        .admin_send("POST", "/admin/plugins/components/activate", body)
        .await;

    assert_eq!(status, 422, "{answer}");
    assert!(
        answer.contains("diary: acloud:platform/live@1.0.0#read"),
        "{answer}"
    );
    let body = json!({
        "artifacts": [{ "plugin": "diary", "digest": digest }],
        "expectedRevision": world.revision().await,
    });
    let response = world
        .app
        .post("/admin/plugins/components/activate")
        .acting_as(&world.admin)
        .with_session(crate::support::confirmed())
        .header("x-acloud-zone", "admin")
        .header("x-inertia", "true")
        .json(body)
        .header("accept", "text/html, application/xhtml+xml")
        .await;
    response.assert_invalid(&["generation", "needsUpdate"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn whoever_opens_an_app_that_no_longer_fits_is_told_that_it_needs_an_update() {
    let world = World::new().await;
    let digest = installed_before_the_server_was_updated(&world).await;
    installed_with_a_page(&world, &digest).await;
    assert_eq!(app_page(&world, "diary").await["card"]["needsUpdate"], true);

    for person in [&world.admin, &world.member] {
        let response = world
            .app
            .get("/apps/diary")
            .acting_as(person)
            .header("x-acloud-zone", "admin")
            .await;
        response.assert_ok();
        let page = response.assert_inertia();
        page.component("plugins/View");
        assert_eq!(page.prop("outdated"), Some(&json!("diary")));
        assert_eq!(page.prop("plugin"), None);
        let listed = page.prop("installedApps").and_then(|apps| apps.as_array());
        assert!(listed.is_some_and(|apps| apps.iter().any(|app| app["id"] == "diary")));
    }
    let call = world
        .app
        .get("/apps/diary")
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("x-plugin-call", "1")
        .await;
    assert_eq!(call.status().as_u16(), 503);
}
