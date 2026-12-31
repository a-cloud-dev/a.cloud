use std::path::Path;
use std::sync::{Arc, Mutex};

use acloud_core::Cloud;
use acloud_core::backup::AppKey;
use acloud_core::iam::By;
use acloud_core::testing::{committed, plugin_store};
use serde_json::{Value, json};
use tracing::Dispatch;
use tracing::subscriber::NoSubscriber;
use tracing_subscriber::filter::LevelFilter;

use crate::component_http::fixtures::Fixture;
use crate::component_http::recorded::newest;
use crate::component_http::store_world::{REGISTRY, Shelf, release};
use crate::component_http::world::World;

const APP: &str = "chain-tail";
const TOKEN: &str = "read-me-7-and-tell-nobody";
const TOKEN_PATH: &str = "/admin/store/registries/fixtures/token";

async fn behind_a_door() -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[release(APP, "1.0.0", Fixture::Tail)]);
    shelf.door.asks_for(TOKEN);
    world.subscribe(&shelf).await;
    (world, shelf)
}

async fn source(world: &World) -> Value {
    let store = world.page("/admin/store", "admin/Store", "store").await;
    let all = store["registries"].as_array().expect("registries");
    let ours = all.iter().find(|one| one["id"] == REGISTRY);
    ours.expect("the source").clone()
}

async fn enter(world: &World, token: &str) -> (u16, Value) {
    let (status, body) = world
        .admin_send("PUT", TOKEN_PATH, json!({ "token": token }))
        .await;
    (status, serde_json::from_str(&body).unwrap_or_default())
}

fn tokens_told(shelf: &Shelf) -> Vec<Option<String>> {
    shelf
        .door
        .heard()
        .into_iter()
        .map(|(_, told)| told)
        .collect()
}

#[derive(Clone, Default)]
struct Logs(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Logs {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("logs").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn mentions_the_token(folder: &Path) -> bool {
    std::fs::read_dir(folder)
        .expect("a folder")
        .flatten()
        .any(|entry| {
            let path = entry.path();
            if path.is_dir() {
                return mentions_the_token(&path);
            }
            let content = std::fs::read(&path).expect("a file");
            content
                .windows(TOKEN.len())
                .any(|part| part == TOKEN.as_bytes())
        })
}

#[tokio::test]
async fn an_app_of_a_private_source_is_installed_with_its_token() {
    let (world, shelf) = behind_a_door().await;
    let before = source(&world).await;
    assert_eq!(before["syncError"], "registry_token_needed");
    assert_eq!(
        (&before["token"], &before["pluginCount"]),
        (&Value::Null, &json!(0))
    );
    assert!(tokens_told(&shelf).iter().all(Option::is_none));

    let (status, body) = enter(&world, TOKEN).await;

    assert_eq!(status, 302, "{body}");
    let after = source(&world).await;
    assert_eq!(
        (&after["syncError"], &after["pluginCount"]),
        (&Value::Null, &json!(1))
    );
    assert_eq!(after["token"]["setBy"], world.admin.user.display_name);
    assert!(after["token"]["setAt"].as_i64().is_some_and(|at| at > 0));
    world.take_offer(APP).await;
    let bearer = Some(format!("Bearer {TOKEN}"));
    let told = shelf.door.heard();
    assert!(told.iter().any(|(path, _)| path.ends_with(".acpkg")));
    assert!(told.iter().all(|(_, one)| *one == bearer), "{told:?}");
}

#[tokio::test]
async fn a_source_is_added_with_its_token_and_a_wrong_one_says_so() {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(&[release(APP, "1.0.0", Fixture::Tail)]);
    shelf.door.asks_for(TOKEN);
    let entry = json!({
        "name": "Fixtures",
        "url": format!("{}/index.json", shelf.url),
        "publicKeyEd25519": shelf.key(),
        "token": TOKEN,
    });
    let path = "/admin/store/registries";
    let (status, body) = world.admin_send("POST", path, entry).await;
    assert_eq!(status, 302, "{body}");
    assert_eq!(source(&world).await["pluginCount"], 1);

    let (status, body) = enter(&world, "another-one").await;

    assert_eq!(status, 302, "{body}");
    assert_eq!(source(&world).await["syncError"], "registry_token_refused");
    let (status, body) = world.admin_send("DELETE", TOKEN_PATH, json!({})).await;
    assert_eq!(status, 302, "{body}");
    let bare = source(&world).await;
    assert_eq!(
        (&bare["token"], &bare["syncError"]),
        (&Value::Null, &json!("registry_token_needed"))
    );
}

#[tokio::test]
async fn a_token_stays_out_of_logs_answers_the_trail_and_backups() {
    let logs = Logs::default();
    let writer = logs.clone();
    let seen = tracing_subscriber::fmt()
        .with_max_level(LevelFilter::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _listening = tracing::subscriber::set_default(seen);
    let _second_so_that_no_other_test_decides_for_the_first = Dispatch::new(NoSubscriber::new());
    let (world, shelf) = behind_a_door().await;
    assert_eq!(enter(&world, TOKEN).await.0, 302);
    shelf.door.asks_for("something else");
    let sync = format!("/admin/store/registries/{REGISTRY}/sync");
    let (refused, answer) = world.admin_send("POST", &sync, json!({})).await;
    assert_eq!(refused, 422, "{answer}");
    let (status, two) = enter(&world, &format!("{TOKEN} {TOKEN}")).await;
    assert_eq!(
        (status, &two["code"]),
        (422, &json!("registry_token_invalid"))
    );

    let cloud = world.app.resolve::<Cloud>().await;
    let trail = plugin_store::audit_text(&cloud.db).await.expect("audit");
    let written = newest(&world, 20).await;
    assert!(
        written
            .iter()
            .any(|row| row.action == "admin.registry.token_set")
    );
    let props = source(&world).await;
    let logged = String::from_utf8_lossy(&logs.0.lock().expect("logs")).into_owned();
    assert!(
        logged.contains("plugin_registries"),
        "the log was not listened to"
    );
    let trail = format!("{trail:?}");
    for said in [answer, two.to_string(), trail, props.to_string(), logged] {
        assert!(!said.contains(TOKEN), "{said}");
    }
    let folder = tempfile::tempdir().expect("a folder");
    let backup = folder.path().join("backup");
    let key = AppKey {
        value: "a key of the test",
        from_environment: true,
    };
    cloud.backups.create(&backup, key).await.expect("a backup");
    assert!(!mentions_the_token(&backup));
}

#[tokio::test]
async fn a_token_ends_with_the_place_it_was_entered_for() {
    let (world, shelf) = behind_a_door().await;
    assert_eq!(enter(&world, TOKEN).await.0, 302);
    let index = shelf.files.read().expect("files")["/index.json"].clone();
    let signature = shelf.files.read().expect("files")["/index.json.sig"].clone();
    shelf.put("/new/index.json", index);
    shelf.put("/new/index.json.sig", signature);
    let move_to = async |url: String| {
        let entry = json!({ "name": "Fixtures", "url": url, "publicKeyEd25519": shelf.key() });
        let path = "/admin/store/registries";
        let (status, body) = world.admin_send("POST", path, entry).await;
        assert_eq!(status, 302, "{body}");
    };

    move_to(format!("{}/new/index.json", shelf.url)).await;
    let near = source(&world).await;
    assert_ne!(near["token"], Value::Null);
    assert_eq!(near["syncError"], Value::Null);

    let other = Shelf::open().await;
    other.publish(&[release(APP, "1.0.0", Fixture::Tail)]);
    move_to(format!("{}/index.json", other.url)).await;

    let far = source(&world).await;
    assert_eq!(
        (&far["token"], &far["pluginCount"]),
        (&Value::Null, &json!(1))
    );
    let told = tokens_told(&other);
    assert!(!told.is_empty() && told.iter().all(Option::is_none));
    let written = newest(&world, 20).await;
    let removed = written
        .iter()
        .filter(|row| row.action == "admin.registry.token_remove");
    assert_eq!(removed.count(), 1);
}

#[tokio::test]
async fn a_token_needs_an_encrypted_way() {
    let world = World::new().await;
    let entry = json!({
        "name": "Fixtures",
        "url": "http://192.0.2.1/index.json",
        "publicKeyEd25519": "a".repeat(64),
        "token": TOKEN,
    });
    let path = "/admin/store/registries";

    let (status, body) = world.admin_send("POST", path, entry).await;

    let said: Value = serde_json::from_str(&body).expect("a reason");
    assert_eq!((status, &said["field"]), (422, &json!("token")), "{body}");
    assert_eq!(said["code"], "registry_token_unencrypted");
    let store = world.page("/admin/store", "admin/Store", "store").await;
    let all = store["registries"].as_array().expect("registries");
    assert!(!all.iter().any(|one| one["id"] == REGISTRY));
}

#[tokio::test]
async fn a_token_that_cannot_be_opened_is_asked_for_again_and_nothing_is_sent() {
    let (world, shelf) = behind_a_door().await;
    let url = format!("{}/index.json", shelf.url);
    let cloud = world.app.resolve::<Cloud>().await;
    let elsewhere = json!({ "origin": "https://apps.example", "token": TOKEN }).to_string();
    let sealing = async || laravel::crypt::encrypt_string(&elsewhere);
    let bound_elsewhere = world.app.scope(sealing).await;
    let of_another_key = "sealed with another key".to_owned();
    shelf.door.heard();
    for sealed in [bound_elsewhere.expect("sealed"), of_another_key] {
        committed(&cloud, async |tx| {
            let by = By::System("test");
            acloud_apps::registry_token::set_token(tx, (REGISTRY, &url), &sealed, &by).await
        })
        .await
        .expect("stored");
        let sync = format!("/admin/store/registries/{REGISTRY}/sync");

        let (status, body) = world.admin_send("POST", &sync, json!({})).await;

        assert_eq!(status, 422, "{body}");
        assert_eq!(
            source(&world).await["syncError"],
            "registry_token_unreadable"
        );
        assert!(shelf.door.heard().is_empty());
    }
}
