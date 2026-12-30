use acloud_apps::{
    ComponentArtifact, ComponentError, ComponentInstall, ComponentStaging, ComponentSubscription,
    Cutover, RequestedCapability,
};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_files::blobs::BlobStream;
use bytes::Bytes;
use serde_json::{Value, json};

use crate::guest::guest;
use crate::harness::SCOPE;

pub const WIDE: &str = "wide";
pub const CONFIG: &str = "acloud:platform/config";

#[derive(Default)]
pub struct Next<'a> {
    pub manifest: Value,
    pub capabilities: Vec<RequestedCapability<'a>>,
    pub hears: Vec<(&'a str, &'a str)>,
}

pub fn heard(digest: &str, (source, name): (&str, &str)) -> ComponentSubscription {
    ComponentSubscription {
        consumer: WIDE.to_owned(),
        consumer_digest: digest.to_owned(),
        source: source.to_owned(),
        name: name.to_owned(),
        approved: true,
        text: None,
        sender: None,
        undeclared: false,
    }
}

async fn stored(cloud: &Cloud) -> String {
    let stream: BlobStream = Box::pin(futures_util::stream::iter([Ok::<_, std::io::Error>(
        Bytes::from_static(guest()),
    )]));
    cloud.blobs.store(stream, None, ()).await.unwrap().0.hash
}

pub async fn installed(cloud: &Cloud, next: &Next<'_>, by: &By<'_>) -> Result<(), ComponentError> {
    let content = next.manifest.to_string();
    let digest = blake3::hash(content.as_bytes()).to_hex().to_string();
    let blob = stored(cloud).await;
    let subscriptions: Vec<_> = next.hears.iter().map(|one| heard(&digest, *one)).collect();
    let authority = format!("authority-{WIDE}");
    let version = format!("2.0.0-{}", &digest[..8]);
    let expected_revision = {
        let mut c = cloud.connection().await?;
        acloud_apps::standing(&mut c, SCOPE).await?.revision
    };
    let install = ComponentInstall {
        scope: SCOPE,
        staging: ComponentStaging {
            artifact: ComponentArtifact {
                plugin_id: WIDE,
                version: &version,
                digest: &digest,
                blob_hash: &blob,
                authority: &authority,
            },
            manifest: &next.manifest,
            imports: &[],
            exports: &[],
            migrations: &[],
            files: &[],
            registry_id: None,
        },
        capabilities: &next.capabilities,
        connections: &[],
        subscriptions: Some(&subscriptions),
        artwork: None,
        page: None,
        expected_revision,
        cutover: Cutover::Drain,
        turn_on: false,
    };
    let planned = acloud_apps::plan(&cloud.base, &install, by).await?;
    committed(cloud, async |tx| {
        acloud_apps::install(tx, &install, &planned, by)
            .await
            .map(drop)
    })
    .await
}

pub const fn asks<'a>(capability: &'a str, resource: Option<&'a str>) -> RequestedCapability<'a> {
    RequestedCapability {
        capability,
        resource,
    }
}

pub fn today(words: &str) -> Next<'static> {
    Next {
        manifest: json!({
            "capabilities": {"scopes": [CONFIG], "http": ["api.example.test"]},
            "opens": [{"types": ["text/plain"], "path": "/open", "name": {"en": words}}],
            "subscriptions": [{"source": "platform", "name": "file.changed"}],
        }),
        capabilities: vec![asks(CONFIG, None)],
        hears: vec![("platform", "file.changed")],
    }
}

fn widened(
    section: &str,
    wider: Value,
    more: Option<RequestedCapability<'static>>,
) -> Next<'static> {
    let mut next = today("Read");
    next.manifest[section] = wider;
    next.capabilities.extend(more);
    next
}

pub fn wider_versions() -> Vec<(&'static str, Next<'static>)> {
    let scopes = json!({"scopes": [CONFIG, "acloud:platform/files"], "http": ["api.example.test"]});
    let mut event = today("Read");
    let heard = json!({"source": "platform", "name": "person.removed"});
    event.manifest["subscriptions"]
        .as_array_mut()
        .unwrap()
        .push(heard);
    event.hears.push(("platform", "person.removed"));
    let kinds = json!([{"types": ["text/plain", "text/csv"], "path": "/open"}]);
    let property = json!({"principal": [{"namespace": "DAV:", "name": "home", "hrefs": ["/a"]}]});
    let port = json!([{"port": 7400, "encryption": "always"}]);
    let host = Some(asks("http", Some("api.example.test")));
    vec![
        (
            "a permission",
            widened(
                "capabilities",
                scopes,
                Some(asks("acloud:platform/files", None)),
            ),
        ),
        ("an address", widened("begins", json!([]), host)),
        (
            "a port",
            widened("ports", port, Some(asks("inbound", Some("7400")))),
        ),
        (
            "a public path",
            widened("serves", json!([{"path": "/wide"}]), None),
        ),
        ("a property for clients", widened("dav", property, None)),
        ("a file kind", widened("opens", kinds, None)),
        (
            "a new kind of file",
            widened("creates", json!([{"type": "text/csv"}]), None),
        ),
        (
            "something to begin",
            widened("begins", json!([{"kind": "note"}]), None),
        ),
        (
            "a function for others",
            widened("provides", json!([{"name": "cards"}]), None),
        ),
        ("an event", event),
    ]
}
