use laravel::testing::prelude::*;
use serde_json::json;

use super::world::World;

const PLUGIN: &str = "sdk-probe";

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
    for interface in ["identity", "sql", "events", "jobs"] {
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
#[ignore = "needs a package built with fixtures/sdk-probe/build.sh"]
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
    let (status, body) = send(&world, "whoami", None).await;
    assert_eq!(
        (status, body.as_str()),
        (200, "\"component-member\""),
        "{body}"
    );
}
