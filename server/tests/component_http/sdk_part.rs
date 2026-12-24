use std::time::Duration;

use acloud_core::Cloud;
use serde_json::json;
use tempfile::TempDir;

use super::part_client::{Client, FIRST, PATIENCE, certified};
use super::world::World;

const PLUGIN: &str = "notes";
const BELL: &str = "bell";
const PORT: u16 = 7500;
const BELL_PORT: u16 = 7501;
const VISITORS: usize = 20;

async fn allow(
    world: &World,
    plugin: &str,
    digest: &str,
    capability: &str,
    resource: Option<String>,
) {
    let body = json!({
        "plugin": plugin, "digest": digest,
        "capability": capability, "resource": resource, "granted": true,
    });
    let path = "/admin/plugins/components/grants";
    let (status, body) = world.admin_send("PUT", path, body).await;
    assert_eq!(status, 302, "{body}");
}

async fn install(world: &World, plugin: &str, built: &str, port: u16, capabilities: &[&str]) {
    let path = std::env::var(built).expect("the path of the built package");
    let package = std::fs::read(path).expect("the built package");
    let (status, body) = world.submit(plugin, "0.1.0", &package).await;
    assert_eq!(status, 200, "{body}");
    let desired = format!("/admin/plugins/{plugin}/component-desired");
    let enabled = json!({ "enabled": true });
    let (status, body) = world.admin_send("PUT", &desired, enabled).await;
    assert_eq!(status, 302, "{body}");
    let digest = acloud_plugins::sha256_hex(&package);
    let artifacts = json!([{ "plugin": plugin, "digest": digest }]);
    let wanted = json!({ "artifacts": artifacts, "expectedRevision": world.revision().await });
    let path = "/admin/plugins/components/activate";
    let (status, body) = world.admin_send("POST", path, wanted).await;
    assert_eq!(status, 302, "{body}");
    for capability in capabilities {
        allow(world, plugin, &digest, capability, None).await;
    }
    allow(world, plugin, &digest, "inbound", Some(port.to_string())).await;
}

async fn world_with_ports() -> (World, TempDir) {
    let files = TempDir::new().expect("folder");
    let paths = certified(&files);
    let world = World::configured(&[
        ("PLUGIN_PORTS_HOST", FIRST),
        ("PLUGIN_TLS_CERT", paths[0].to_str().expect("path")),
        ("PLUGIN_TLS_KEY", paths[1].to_str().expect("path")),
    ])
    .await;
    (world, files)
}

async fn visit(port: u16, greeting: &str) -> Client {
    let entering = async {
        loop {
            if let Some(client) = Client::unasked(FIRST, port).await {
                return client;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let entered = tokio::time::timeout(PATIENCE, entering).await;
    let mut client = entered.expect("the port opens");
    assert_eq!(client.hear().await.as_deref(), Some(greeting));
    client
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the example of the guide, built with the SDK"]
async fn the_example_of_the_guide_runs_on_the_platform() {
    let (world, _files) = world_with_ports().await;
    let capabilities = ["acloud:platform/sql", "acloud:platform/identity"];
    install(&world, PLUGIN, "ACLOUD_SDK_PART", PORT, &capabilities).await;
    app::testing::keep_plugin_parts(&world.app).await;
    let cloud = world.app.resolve::<Cloud>().await;
    let member = &world.member.user;
    let issued = cloud.tokens.issue_for(member.id, "lamp", Some(PLUGIN));
    let (_, secret) = issued.await.expect("a password for the app");

    let mut stranger = visit(PORT, "name and password").await;
    let refused = stranger.ask(&format!("{} wrong", member.username)).await;
    assert_eq!(refused, "no");
    assert!(stranger.is_closed_within(PATIENCE).await);

    let mut clients = Vec::new();
    for _ in 0..VISITORS {
        let mut client = visit(PORT, "name and password").await;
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

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the bell of the SDK, built with it"]
async fn a_step_written_with_the_sdk_tells_the_connections_that_listen() {
    let (world, _files) = world_with_ports().await;
    install(
        &world,
        BELL,
        "ACLOUD_SDK_BELL",
        BELL_PORT,
        &["acloud:platform/live"],
    )
    .await;
    app::testing::keep_plugin_parts(&world.app).await;
    let mut inside = visit(BELL_PORT, "listening").await;
    let mut outside = visit(BELL_PORT, "listening").await;

    outside.say("nobody").await;
    assert_eq!(outside.hear().await.as_deref(), Some("refused"));
    outside.say("ada").await;

    assert_eq!(inside.hear().await.as_deref(), Some("ada is here"));
    let mut heard = [outside.hear().await, outside.hear().await].map(Option::unwrap_or_default);
    heard.sort();
    assert_eq!(heard, ["ada is here", "rung"]);
    app::testing::stop_component_runtime(&world.app)
        .await
        .expect("stopped");
}
