use std::time::Duration;

use acloud_apps::{ArtifactRef, Cutover, DEFAULT_COMPONENT_SCOPE, Expected, To, switch};
use acloud_core::Cloud;
use acloud_core::iam::By;
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};

use crate::component_http::fixtures::Fixture;
use crate::component_http::kept_logs::Logs;
use crate::component_http::part_client::{Client, FIRST, PATIENCE, SCANNER, SCHEMA, Site, section};
use crate::component_http::world::{World, package};
use crate::free_ports::free_port;

const SCOPES: &str = "[capabilities]\nscopes = [\"acloud:platform/sql\", \
    \"acloud:platform/identity\", \"acloud:platform/live\", \"acloud:platform/secrets\"]\n";

async fn staged(world: &World, version: &str, package: &[u8]) -> String {
    let (status, body) = world.submit(SCANNER, version, package).await;
    assert_eq!(status, 200, "{body}");
    acloud_plugins::sha256_hex(package)
}

async fn served_since_before_the_update(world: &World, port: u16) {
    let sections = format!("{SCOPES}{}", section(port, "none"));
    let old = package(SCANNER, "1.0.0", Fixture::DatedPart, &sections, &[]);
    let digest = staged(world, "1.0.0", &old).await;
    let desired = format!("/admin/plugins/{SCANNER}/component-desired");
    let on = json!({ "enabled": true });
    assert_eq!(world.admin_send("PUT", &desired, on).await.0, 302);
    allow_port(world, &digest, port).await;
    let cloud = world.app.resolve::<Cloud>().await;
    let artifacts = [ArtifactRef::new(SCANNER, &digest)];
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

async fn allow_port(world: &World, digest: &str, port: u16) {
    let grant = json!({ "plugin": SCANNER, "digest": digest, "capability": "inbound-plain",
        "resource": port.to_string(), "granted": true });
    let path = "/admin/plugins/components/grants";
    let (status, body) = world.admin_send("PUT", path, grant).await;
    assert_eq!(status, 302, "{body}");
}

async fn health(world: &World) -> Value {
    let checks = world.page("/admin/health", "admin/Health", "checks").await;
    let checks = checks.as_array().expect("checks");
    let found = checks.iter().find(|check| check["id"] == "connections");
    found.cloned().unwrap_or_default()
}

async fn health_error(world: &World) -> String {
    let found = async {
        loop {
            let check = health(world).await;
            if check["status"] == "error" {
                return check["facts"].to_string();
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let found = tokio::time::timeout(PATIENCE, found).await;
    found.expect("the health page says so")
}

async fn updated(world: &World, port: u16) {
    let sections = format!("{SCOPES}{}", section(port, "none"));
    let files = [("migrations/0001_notes.sql", SCHEMA)];
    let next = package(SCANNER, "2.0.0", Fixture::Scanner, &sections, &files);
    let digest = staged(world, "2.0.0", &next).await;
    allow_port(world, &digest, port).await;
    let body = json!({
        "artifacts": [{ "plugin": SCANNER, "digest": digest }],
        "expectedRevision": world.revision().await,
    });
    let path = "/admin/plugins/components/activate";
    let (status, body) = world.admin_send("POST", path, body).await;
    assert_eq!(status, 302, "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_part_of_an_app_that_no_longer_fits_stays_shut_says_why_and_begins_after_the_update() {
    let world = World::configured(&[("PLUGIN_PORTS_HOST", FIRST)]).await;
    let port = free_port();
    served_since_before_the_update(&world, port).await;
    app::testing::keep_plugin_parts(&world.app).await;

    let told = health_error(&world).await;

    assert!(told.contains(SCANNER), "{told}");
    assert!(told.contains("needs an update"), "{told}");
    assert!(TcpStream::connect((FIRST, port)).await.is_err());

    updated(&world, port).await;

    let opened = async {
        loop {
            if let Some(client) = Client::plain(FIRST, port).await {
                return client;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let opened = tokio::time::timeout(PATIENCE, opened).await;
    let mut client = opened.expect("the port opens");
    assert_eq!(client.ask("echo back").await, "back");
}

const TWO_ATTEMPTS: Duration = Duration::from_secs(33);

#[tokio::test]
async fn a_part_that_still_cannot_start_says_so_once() {
    let logs = Logs::keep();
    let site = Site::hosted("always", false).await;
    site.health_until("error").await;

    tokio::time::sleep(TWO_ATTEMPTS).await;

    assert_eq!(times(&logs, CANNOT_START), 1, "{}", logs.text());
}

const CANNOT_START: &str = "a permanent part cannot start";

fn times(logs: &Logs, words: &str) -> usize {
    logs.text()
        .lines()
        .filter(|line| line.contains(words))
        .count()
}

async fn until_said(logs: &Logs, words: &str) {
    let said = async {
        while times(logs, words) == 0 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let said = tokio::time::timeout(PATIENCE, said).await;
    assert!(said.is_ok(), "{words}: {}", logs.text());
}

#[tokio::test]
async fn a_part_says_a_new_reason_and_that_it_runs_again() {
    let logs = Logs::keep();
    let site = Site::waiting_for_its_certificate().await;
    let taken = TcpListener::bind((FIRST, site.port)).await;
    until_said(&logs, "PLUGIN_TLS_CERT").await;

    site.certify();
    until_said(&logs, "in use").await;

    assert_eq!(times(&logs, CANNOT_START), 2, "{}", logs.text());
    assert_eq!(times(&logs, "runs again"), 0, "{}", logs.text());
    drop(taken.expect("the port is free"));
    until_said(&logs, "a permanent part runs again").await;
    assert_eq!(site.connect(FIRST).await.ask("echo open").await, "open");
    assert_eq!(times(&logs, CANNOT_START), 2, "{}", logs.text());
}
