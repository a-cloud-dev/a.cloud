use acloud_base::secret::unix_now;
use acloud_core::Cloud;
use acloud_core::capabilities::{Capabilities, now_millis};
use acloud_core::plugins::DEFAULT_COMPONENT_SCOPE;
use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::json;

use super::world::World;

const PLUGIN: &str = "sdk-probe";
const INTERFACES: [&str; 10] = [
    "identity",
    "authorization",
    "sql",
    "events",
    "jobs",
    "notifications",
    "directory",
    "search",
    "live",
    "blobs",
];

async fn activate(world: &World, package: &[u8]) {
    let (status, body) = world.submit(PLUGIN, "0.1.0", package).await;
    assert_eq!(status, 200, "{body}");
    let desired = format!("/admin/plugins/{PLUGIN}/component-desired");
    let (status, body) = world
        .admin_send("PUT", &desired, json!({ "enabled": true }))
        .await;
    assert_eq!(status, 302, "{body}");
    let body = json!({
        "consumer": PLUGIN, "consumerDigest": acloud_plugins::sha256_hex(package),
        "source": PLUGIN, "name": "note-added", "approved": true,
    });
    let (status, body) = world
        .admin_send("PUT", "/admin/plugins/components/subscriptions", body)
        .await;
    assert_eq!(status, 302, "{body}");
    let artifacts = json!([{ "plugin": PLUGIN, "digest": acloud_plugins::sha256_hex(package) }]);
    let body = json!({ "artifacts": artifacts, "expectedRevision": world.revision().await });
    let (status, body) = world
        .admin_send("POST", "/admin/plugins/components/activate", body)
        .await;
    assert_eq!(status, 302, "{body}");
}

async fn grant_all(world: &World, package: &[u8]) {
    let digest = acloud_plugins::sha256_hex(package);
    for interface in INTERFACES {
        let body = json!({
            "plugin": PLUGIN, "digest": digest,
            "capability": format!("acloud:platform/{interface}"), "granted": true,
        });
        let (status, body) = world
            .admin_send("PUT", "/admin/plugins/components/grants", body)
            .await;
        assert_eq!(status, 302, "{body}");
    }
}

async fn send(world: &World, path: &str, note: Option<&str>) -> (u16, String) {
    let url = format!("/plugins/{PLUGIN}/api/{path}");
    let request = match note {
        Some(title) => world
            .app
            .post(&url)
            .json(json!({ "title": title, "done": false })),
        None => world.app.get(&url),
    };
    let response = request
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("content-type", "application/json")
        .await;
    (response.status().as_u16(), response.text())
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a built package, and the store install does not approve subscriptions yet"]
async fn a_plugin_built_with_the_sdk_runs_on_the_platform() {
    let path = std::env::var("ACLOUD_SDK_PACKAGE").expect("ACLOUD_SDK_PACKAGE");
    let package = std::fs::read(path).expect("the built package");
    let world = World::new().await;
    activate(&world, &package).await;
    grant_all(&world, &package).await;

    let (status, body) = send(&world, "notes", Some("lamp")).await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = send(&world, "notes", None).await;
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("\"lamp\""), "{body}");
    let followed = async {
        loop {
            world.app.tick("plugin-work").await.expect("the tick");
            let (status, body) = send(&world, "notes", None).await;
            assert_eq!(status, 200, "{body}");
            if body.contains("\"followed lamp\"") {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(20), followed)
        .await
        .expect("the event is heard and the job writes its note");
    let (status, body) = send(&world, "spill", Some("unused")).await;
    assert_ne!(status, 200, "a lost transaction is an error: {body}");
    let (status, notes) = send(&world, "notes", None).await;
    assert_eq!(status, 200, "{notes}");
    assert!(!notes.contains("the spill"), "{notes}");
    all_five_services(&world).await;
    let (status, body) = send(&world, "whoami", None).await;
    assert_eq!(
        (status, body.as_str()),
        (200, "\"component-member\""),
        "{body}"
    );
}

async fn bell(world: &World) -> Vec<String> {
    let cloud = world.app.resolve::<Cloud>().await;
    let listed = cloud
        .notifications
        .list(world.admin.user.id, 20, None)
        .await;
    listed
        .expect("the bell")
        .into_iter()
        .map(|one| one.title)
        .collect()
}

async fn found(world: &World, account: &Account, word: &str) -> String {
    let cloud = world.app.resolve::<Cloud>().await;
    Capabilities::new(cloud.db.clone())
        .prepare_work(DEFAULT_COMPONENT_SCOPE, unix_now() * 1_000_000)
        .await
        .expect("the plugin's entries");
    cloud.search.index_now().await.expect("the index");
    let url = format!("/search/full?q={word}&longer=true");
    world.app.get(&url).acting_as(account).await.text()
}

async fn all_five_services(world: &World) {
    let cloud = world.app.resolve::<Cloud>().await;
    let listening = cloud.plugin_changes.follow(now_millis()).await;
    let mut changes = listening.expect("listening").changes;

    let (status, body) = send(world, "announce/component-admin", Some("lantern")).await;
    assert_eq!(status, 200, "{body}");
    let id: String = serde_json::from_str(&body).expect("a blob id");

    let change = tokio::time::timeout(std::time::Duration::from_secs(10), changes.recv())
        .await
        .expect("a change in time")
        .expect("an open channel")
        .expect("a change, not a lost connection");
    assert_eq!(change.plugin, PLUGIN);
    assert_eq!(bell(world).await, ["lantern was announced"]);
    let hits = found(world, &world.admin, "lantern").await;
    assert!(hits.contains("lantern"), "{hits}");
    let (status, body) = send(world, &format!("copies/{id}"), None).await;
    assert_eq!((status, body.as_str()), (200, "\"lantern\""), "{body}");
}
