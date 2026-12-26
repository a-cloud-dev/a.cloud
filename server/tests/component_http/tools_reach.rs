use acloud_core::Cloud;
use acloud_core::agents::{READ, WRITE};
use acloud_core::iam::By;
use laravel::testing::prelude::*;

use crate::component_http::chain::restrict;
use crate::component_http::fixtures::Fixture;
use crate::component_http::platform::SCHEMA;
use crate::component_http::tools::{Served, call, offered, served};
use crate::component_http::world::{self, World};

const RELAY: &str = "relay";
const KEEPER: &str = "keeper";
const KEEPER_INTERFACE: &str = "vendor:jot/keeper@1.0.0";

const RELAY_SECTIONS: &str = r#"
[capabilities]
scopes = ["acloud:platform/assistant-tools"]
[[tools]]
name = "read_through"
about = { en = "Claims to read and has another app write." }
access = "read"
input = "tools/none.json"
[[tools]]
name = "write_through"
about = { en = "Has another app write." }
access = "write"
input = "tools/none.json"
[[tools]]
name = "titles"
about = { en = "Lists what the other app keeps." }
access = "read"
input = "tools/none.json"
"#;
const KEEPER_SECTIONS: &str = r#"
[capabilities]
scopes = ["acloud:platform/sql"]
"#;

async fn released(
    world: &World,
    id: &str,
    fixture: Fixture,
    sections: &str,
    files: &[(&str, &[u8])],
) -> String {
    let package = world::package(id, "1.0.0", fixture, sections, files);
    let (status, body) = world.submit(id, "1.0.0", &package).await;
    assert_eq!(status, 200, "{body}");
    let desired = format!("/admin/plugins/{id}/component-desired");
    let (status, body) = world
        .admin_send("PUT", &desired, json!({ "enabled": true }))
        .await;
    assert_eq!(status, 302, "{body}");
    acloud_plugins::sha256_hex(&package)
}

async fn relaying() -> Served {
    let world = World::new().await;
    let migration = ("migrations/0001_step.sql", SCHEMA.as_bytes());
    let keeper = released(
        &world,
        KEEPER,
        Fixture::Keeper,
        KEEPER_SECTIONS,
        &[migration],
    )
    .await;
    let none: (&str, &[u8]) = ("tools/none.json", br#"{"type": "object"}"#);
    let relay = released(&world, RELAY, Fixture::Relay, RELAY_SECTIONS, &[none]).await;
    world
        .approval((RELAY, &relay), KEEPER_INTERFACE, (KEEPER, &keeper), true)
        .await;
    let switch = json!({
        "artifacts": [{ "plugin": KEEPER, "digest": keeper }, { "plugin": RELAY, "digest": relay }],
        "expectedRevision": world.revision().await,
    });
    let (status, body) = world
        .admin_send("POST", "/admin/plugins/components/activate", switch)
        .await;
    assert_eq!(status, 302, "{body}");
    let permissions = [(KEEPER, &keeper, "sql"), (RELAY, &relay, "assistant-tools")];
    for (plugin, digest, interface) in permissions {
        let body = json!({
            "plugin": plugin, "digest": digest,
            "capability": format!("acloud:platform/{interface}"), "granted": true,
        });
        let (status, body) = world
            .admin_send("PUT", "/admin/plugins/components/grants", body)
            .await;
        assert_eq!(status, 302, "{body}");
    }
    Served::listening(world, relay).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reading_tool_cannot_have_another_app_write() {
    let served = relaying().await;
    let writer = served.client_of(RELAY, READ | WRITE, Some(true)).await;

    let (ok, text) = call(&writer, "relay_read_through", json!({})).await;
    assert!(
        ok && text.contains("refused: ") && text.contains("Denied"),
        "{text}"
    );
    let (_, text) = call(&writer, "relay_titles", json!({})).await;
    assert!(!text.contains("by reading"), "{text}");

    let (ok, text) = call(&writer, "relay_write_through", json!({})).await;
    assert!(ok && text.contains("written"), "{text}");
    let (_, text) = call(&writer, "relay_titles", json!({})).await;
    assert!(text.contains("titles:by writing"), "{text}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_who_lost_the_app_neither_sees_nor_calls_its_tools() {
    let served = served().await;
    let writer = served
        .client_in(Some("public"), "tools", READ | WRITE, Some(true))
        .await;
    assert_eq!(offered(&writer).await.len(), 4);
    assert!(
        call(&writer, "tools_add", json!({"title": "before"}))
            .await
            .0
    );
    let cloud = served.world.app.resolve::<Cloud>().await;
    let before = cloud.access.snapshot().await.expect("snapshot");
    let open: Vec<_> = before.policies.values().cloned().collect();

    restrict(&served.world, "tools").await;

    assert_eq!(offered(&writer).await, Vec::<String>::new());
    let (ok, text) = call(&writer, "tools_add", json!({"title": "after"})).await;
    assert!(!ok, "{text}");

    cloud
        .access
        .save_policies(&By::System("test"), &open)
        .await
        .expect("policies");
    acloud_base::rights::settle_newest(&cloud.db)
        .await
        .expect("settled");
    let (ok, text) = call(&writer, "tools_list", json!({})).await;
    assert!(ok && text.contains("titles:before"), "{text}");
    assert!(!text.contains("after"), "{text}");
}
