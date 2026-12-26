use std::sync::Arc;
use std::time::Duration;

use acloud_core::Cloud;
use rustls::ServerConfig;
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

use super::part_client::{Client, FIRST, PATIENCE, certified};
use super::world::World;

const PLUGIN: &str = "notes";
const BELL: &str = "bell";
const PORT: u16 = 7500;
const BELL_PORT: u16 = 7501;
const COURIER: &str = "courier";
const COURIER_PORT: u16 = 7502;
const FAR_PORT: u16 = 7503;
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

async fn install(
    world: &World,
    plugin: &str,
    built: &str,
    port: u16,
    capabilities: &[&str],
) -> String {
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
    digest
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

fn server_config(files: &TempDir) -> Arc<ServerConfig> {
    let certificate = CertificateDer::from_pem_file(files.path().join("cert.pem"));
    let key = PrivateKeyDer::from_pem_file(files.path().join("key.pem"));
    let chain = vec![certificate.expect("a certificate")];
    let config = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .expect("protocol versions")
        .with_no_client_auth()
        .with_single_cert(chain, key.expect("a key"));
    Arc::new(config.expect("a server"))
}

async fn play_the_far_server(listener: TcpListener, acceptor: TlsAcceptor) -> String {
    let (visitor, _) = listener.accept().await.expect("a visitor");
    let mut plain = BufReader::new(visitor);
    plain.write_all(b"welcome\n").await.expect("written");
    let mut asked = String::new();
    plain.read_line(&mut asked).await.expect("read");
    plain.write_all(b"go\n").await.expect("written");
    let encrypted = acceptor.accept(plain.into_inner()).await;
    let mut encrypted = BufReader::new(encrypted.expect("encrypted"));
    encrypted.read_line(&mut asked).await.expect("read");
    encrypted.write_all(b"fine\n").await.expect("written");
    asked
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the courier of the SDK, built with it"]
async fn a_part_written_with_the_sdk_finds_a_server_and_talks_to_it_encrypted() {
    let (world, files) = world_with_ports().await;
    let digest = install(&world, COURIER, "ACLOUD_SDK_COURIER", COURIER_PORT, &[]).await;
    app::testing::keep_plugin_parts(&world.app).await;
    let mut client = visit(COURIER_PORT, "what").await;
    let denied = client.ask("carry far.test any").await;
    assert!(denied.starts_with("Denied"), "{denied}");
    let anywhere = Some(FAR_PORT.to_string());
    allow(&world, COURIER, &digest, "outbound-any", anywhere).await;
    allow(&world, COURIER, &digest, "lookups", None).await;
    let listener = TcpListener::bind((FIRST, FAR_PORT)).await.expect("bind");
    let acceptor = TlsAcceptor::from(server_config(&files));
    let far = tokio::spawn(play_the_far_server(listener, acceptor));

    let answer = client.ask("carry far.test any").await;

    assert_eq!(answer, "welcome 127.0.0.1 fine");
    assert_eq!(far.await.expect("played"), "secure\nhello\n");
    assert_eq!(client.ask("carry nothing.test any").await, "no servers");
    let private = client.ask("names inside.test").await;
    assert_eq!(private, "no address");
    app::testing::stop_component_runtime(&world.app)
        .await
        .expect("stopped");
}
