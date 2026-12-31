use acloud_apps::management::Owned;
use acloud_apps::{WIDENS, Widens, more_by_itself};
use acloud_core::Cloud;
use acloud_core::iam::{By, Client};
use acloud_core::testing::{committed, releases};
use acloud_people::managers::open_key;
use acloud_plugins::PluginManifest;
use serde_json::{Value, json};

use crate::component_http::world::World;

const HANDLER: &str = "acloud:platform/webhook-handler@1.0.0";

fn with_every_section() -> Value {
    let words = json!({ "en": "Words", "de": "Worte" });
    let written = json!({
        "id": "notes", "name": "Notes", "version": "1.0.0",
        "runtime": "component", "entry": "component.wasm",
        "begins": [{
            "what": "note", "icon": "calendar", "path": "/new", "needs": ["to", "at"],
            "names": words, "takes": { "to": "people", "at": "moment", "a": "line" },
        }],
        "creates": [{ "extension": "note", "template": "assets/empty.note", "names": words }],
        "dav": {
            "compliance": ["notes-access"],
            "principal": [{ "namespace": "urn:notes", "name": "home", "href": ["/dav/{user}/"] }],
        },
        "opens": [{
            "extensions": ["note", "md"], "types": ["text/markdown"], "path": "/open/{file}",
            "write": true,
        }],
        "peers": { "optional": ["contacts"], "listens": ["calendar"] },
        "provides": [{
            "interface": "vendor:notes/list", "reads": ["all"], "changes": ["add"],
            "personal": true, "title": words, "text": words,
        }],
        "serves": [{ "path": "/notes", "name": words, "redirect": "/dav", "post": true }],
        "tools": [{
            "name": "find", "about": words, "access": "write", "input": "find.json",
            "schema": { "type": "object", "properties": { "text": { "type": "string" } } },
        }],
        "webhooks": { "git": {
            "title": words, "repeats": "deliver",
            "signature": { "scheme": "hmac-sha256", "header": "x-signature", "prefix": "sha256=" },
        } },
    });
    let read: PluginManifest = serde_json::from_value(written).expect("a manifest");
    serde_json::to_value(read).expect("a manifest")
}

fn release(version: &'static str, manifest: &Value) -> releases::Spec {
    let spec = releases::spec("notes").version(version).offers(HANDLER);
    spec.manifest(manifest.clone())
}

#[tokio::test]
async fn an_update_with_the_same_sections_needs_no_approval() {
    let world = World::new().await;
    let cloud = world.app.resolve::<Cloud>().await;
    let shelf = releases::world(cloud.db.clone()).expect("a world");
    let manifest = with_every_section();
    let compared: Vec<_> = more_by_itself(None, &manifest)
        .map(|(name, _)| name)
        .collect();
    let alone = WIDENS.iter().filter(|(_, how)| *how == Widens::Alone);
    assert_eq!(compared, alone.map(|(name, _)| *name).collect::<Vec<_>>());
    let first = shelf.stage(release("1.0.0", &manifest)).await;
    let first = first.expect("the first version");
    shelf.activate(&[&first]).await.expect("it runs");
    let writer = world.manager_key("home", &["apps:write"], json!({})).await;
    let opened = committed(&cloud, async |tx| open_key(tx, &writer, "127.0.0.1").await);
    let key = opened.await.expect("the key opens").on("office");
    let by = By::Manager(&cloud.iam, key.expect("a set"), Client::default());
    world.taken(&by, Owned::App("notes")).await;

    let same = shelf.stage_by(release("1.1.0", &manifest), &by).await;

    assert!(same.is_ok(), "{same:?}");
    let mut wider = manifest;
    wider["opens"][0]["extensions"] = json!(["note", "md", "txt"]);
    let more = shelf.stage_by(release("1.2.0", &wider), &by).await;
    let refused = more.expect_err("another kind of file").to_string();
    assert!(refused.contains("txt"), "{refused}");
}
