use std::time::Duration;

use acloud_core::Cloud;
use serde_json::json;
use tempfile::TempDir;

use super::part_client::{Client, FIRST, PATIENCE, certified};
use super::world::World;

const PLUGIN: &str = "notes";
const PORT: u16 = 7500;
const VISITORS: usize = 20;

async fn allow(world: &World, digest: &str, capability: &str, resource: Option<String>) {
    let body = json!({
        "plugin": PLUGIN, "digest": digest,
        "capability": capability, "resource": resource, "granted": true,
    });
    let path = "/admin/plugins/components/grants";
    let (status, body) = world.admin_send("PUT", path, body).await;
    assert_eq!(status, 302, "{body}");
}

async fn install(world: &World, package: &[u8]) {
    let (status, body) = world.submit(PLUGIN, "0.1.0", package).await;
    assert_eq!(status, 200, "{body}");
    let desired = format!("/admin/plugins/{PLUGIN}/component-desired");
    let enabled = json!({ "enabled": true });
    let (status, body) = world.admin_send("PUT", &desired, enabled).await;
    assert_eq!(status, 302, "{body}");
    let digest = acloud_plugins::sha256_hex(package);
    let artifacts = json!([{ "plugin": PLUGIN, "digest": digest }]);
    let wanted = json!({ "artifacts": artifacts, "expectedRevision": world.revision().await });
    let path = "/admin/plugins/components/activate";
    let (status, body) = world.admin_send("POST", path, wanted).await;
    assert_eq!(status, 302, "{body}");
    allow(world, &digest, "acloud:platform/sql", None).await;
    allow(world, &digest, "acloud:platform/identity", None).await;
    allow(world, &digest, "inbound", Some(PORT.to_string())).await;
}

async fn visit() -> Client {
    let entering = async {
        loop {
            if let Some(client) = Client::unasked(FIRST, PORT).await {
                return client;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let entered = tokio::time::timeout(PATIENCE, entering).await;
    let mut client = entered.expect("the port opens");
    assert_eq!(client.hear().await.as_deref(), Some("name and password"));
    client
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the example of the guide, built with the SDK"]
async fn the_example_of_the_guide_runs_on_the_platform() {
    let path = std::env::var("ACLOUD_SDK_PART").expect("ACLOUD_SDK_PART");
    let package = std::fs::read(path).expect("the built package");
    let files = TempDir::new().expect("folder");
    let paths = certified(&files);
    let world = World::configured(&[
        ("PLUGIN_PORTS_HOST", FIRST),
        ("PLUGIN_TLS_CERT", paths[0].to_str().expect("path")),
        ("PLUGIN_TLS_KEY", paths[1].to_str().expect("path")),
    ])
    .await;
    install(&world, &package).await;
    app::testing::keep_plugin_parts(&world.app).await;
    let cloud = world.app.resolve::<Cloud>().await;
    let member = &world.member.user;
    let issued = cloud.tokens.issue_for(member.id, "lamp", Some(PLUGIN));
    let (_, secret) = issued.await.expect("a password for the app");

    let mut stranger = visit().await;
    let refused = stranger.ask(&format!("{} wrong", member.username)).await;
    assert_eq!(refused, "no");
    assert!(stranger.is_closed_within(PATIENCE).await);

    let mut clients = Vec::new();
    for _ in 0..VISITORS {
        let mut client = visit().await;
        let answer = client.ask(&format!("{} {secret}", member.username)).await;
        assert_eq!(answer, "welcome");
        clients.push(client);
    }
    for client in &mut clients {
        assert_eq!(client.ask("buy milk").await, "kept");
    }
    app::testing::stop_component_runtime(&world.app)
        .await
        .expect("stopped");
    for client in &mut clients {
        assert!(client.is_closed_within(PATIENCE).await);
    }
}
