use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::fixtures::Fixture;
use crate::world::{self, World};

const NOTES: &str = "notes";
const INTERFACES: [&str; 5] = ["identity", "authorization", "sql", "config", "log"];
const SCHEMA: &str = include_str!("../fixtures/components/sql/0001_notes.sql");
const SECOND: &str = include_str!("../fixtures/components/sql/0002_done.sql");
const BROKEN: &str = include_str!("../fixtures/components/sql/broken.sql");

fn sections(extra: &str) -> String {
    let scopes: Vec<String> = INTERFACES
        .iter()
        .map(|name| format!("\"acloud:platform/{name}\""))
        .collect();
    format!(
        "[capabilities]\nscopes = [{}]\n[config.instance.greeting]\ntype = \"text\"\n\
         default = \"hello\"\n[[resources]]\nkind = \"note\"\nactions = [\"share\", \"edit\"]\n{extra}",
        scopes.join(", ")
    )
}

async fn release(world: &World, version: &str, extra: &str, migrations: &[&str]) -> String {
    let files: Vec<(String, &str)> = migrations
        .iter()
        .enumerate()
        .map(|(index, sql)| (format!("migrations/{:04}_step.sql", index + 1), *sql))
        .collect();
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, sql)| (path.as_str(), sql.as_bytes()))
        .collect();
    let package = world::package(NOTES, version, Fixture::Notes, &sections(extra), &files);
    let (status, body) = world.offer(NOTES, version, &package).await;
    assert_eq!(status, 200, "{body}");
    let desired = format!("/admin/plugins/{NOTES}/component-desired");
    let (status, body) = world
        .admin_send("PUT", &desired, json!({ "enabled": true }))
        .await;
    assert_eq!(status, 204, "{body}");
    acloud_plugins::sha256_hex(&package)
}

async fn switch(world: &World, digest: &str) -> (u16, String) {
    let body = json!({
        "artifacts": [{ "plugin": NOTES, "digest": digest }],
        "expectedRevision": world.revision().await,
    });
    world
        .admin_send("POST", "/admin/plugins/components/activate", body)
        .await
}

async fn grant(world: &World, digest: &str, interface: &str, granted: bool) {
    let body = json!({
        "plugin": NOTES, "digest": digest,
        "capability": format!("acloud:platform/{interface}"), "granted": granted,
    });
    let (status, body) = world
        .admin_send("PUT", "/admin/plugins/components/grants", body)
        .await;
    assert_eq!(status, 204, "{body}");
}

async fn served(world: &World, digest: &str, migrations: &[&str]) {
    let (status, body) = switch(world, digest).await;
    assert_eq!(status, 200, "{body} {migrations:?}");
    for interface in INTERFACES {
        grant(world, digest, interface, true).await;
    }
}

async fn get(world: &World, path: &str) -> (u16, String) {
    let response = world
        .app
        .get(format!("/plugins/{NOTES}/api/{path}"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .await;
    (response.status().as_u16(), response.text())
}

async fn add(world: &World, title: &str) -> (u16, String) {
    let response = world
        .app
        .post(format!("/plugins/{NOTES}/api/notes"))
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .json(json!(title))
        .await;
    (response.status().as_u16(), response.text())
}

async fn plan(world: &World, digest: &str) -> Value {
    let body = json!({ "artifacts": [{ "plugin": NOTES, "digest": digest }] });
    let (status, body) = world
        .admin_send("POST", "/admin/plugins/components/plan", body)
        .await;
    assert_eq!(status, 200, "{body}");
    serde_json::from_str::<Value>(&body).expect("plan json")["migrations"].clone()
}

async fn assert_settings_apply(world: &World) {
    let settings = format!("/admin/plugins/{NOTES}/component-settings");
    let written = json!({ "name": "greeting", "value": "good day" });
    let (status, body) = world.admin_send("PUT", &settings, written.clone()).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(
        get(world, "notes").await,
        (200, "good day:\"lamp\"".to_owned())
    );
    let unknown = json!({ "name": "nothing", "value": "x" });
    assert_eq!(world.admin_send("PUT", &settings, unknown).await.0, 422);
    let by_member = world
        .app
        .put(&settings)
        .acting_as(&world.member)
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .json(written)
        .await;
    assert_eq!(by_member.status().as_u16(), 403);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guest_uses_the_platform_over_http() {
    let world = World::new().await;
    let digest = release(&world, "1.0.0", "", &[SCHEMA]).await;
    assert_eq!(
        plan(&world, &digest).await,
        json!([{ "plugin": NOTES, "number": 1, "name": "step" }])
    );
    let (status, body) = switch(&world, &digest).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(plan(&world, &digest).await, json!([]));
    assert_eq!(get(&world, "whoami").await, (403, "denied".to_owned()));

    for interface in INTERFACES {
        grant(&world, &digest, interface, true).await;
    }

    assert_eq!(
        get(&world, "whoami").await,
        (200, "component-member".to_owned())
    );
    let (status, id) = add(&world, "lamp").await;
    assert_eq!(status, 200, "{id}");
    assert_eq!(
        get(&world, &format!("check?{id}")).await,
        (200, "true".to_owned())
    );
    assert_eq!(
        get(&world, "notes").await,
        (200, "hello:\"lamp\"".to_owned())
    );
    assert_settings_apply(&world).await;

    grant(&world, &digest, "sql", false).await;
    assert_eq!(get(&world, "notes").await, (403, "denied".to_owned()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_migration_leaves_the_previous_generation_serving() {
    let world = World::new().await;
    let first = release(&world, "1.0.0", "", &[SCHEMA]).await;
    served(&world, &first, &[SCHEMA]).await;
    let second = release(&world, "2.0.0", "", &[SCHEMA, BROKEN]).await;
    let revision = world.revision().await;

    let (status, body) = switch(&world, &second).await;

    assert_eq!(status, 422, "{body}");
    assert_eq!(world.revision().await, revision);
    assert_eq!(get(&world, "notes").await, (200, "hello:".to_owned()));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_older_version_returns_only_when_the_schema_allows_it() {
    for (extra, allowed) in [("", false), ("[database]\ncompatible_from = 1\n", true)] {
        let world = World::new().await;
        let first = release(&world, "1.0.0", "", &[SCHEMA]).await;
        served(&world, &first, &[SCHEMA]).await;
        let second = release(&world, "2.0.0", extra, &[SCHEMA, SECOND]).await;
        served(&world, &second, &[SCHEMA, SECOND]).await;

        let (status, body) = world.rollback(1).await;

        assert_eq!(status, if allowed { 200 } else { 409 }, "{body}");
        assert_eq!(get(&world, "notes").await.0, 200);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_package_is_refused_when_its_manifest_or_migrations_are_wrong() {
    let world = World::new().await;
    let unlisted = world::package(NOTES, "1.0.0", Fixture::Notes, "", &[]);
    let (status, body) = world.offer(NOTES, "1.0.0", &unlisted).await;
    assert_eq!(status, 422, "{body}");

    let files: [(&str, &[u8]); 1] = [("migrations/0001_step.sql", b"GRANT ALL ON notes TO PUBLIC")];
    let dangerous = world::package(NOTES, "1.0.1", Fixture::Notes, &sections(""), &files);
    let (status, body) = world.offer(NOTES, "1.0.1", &dangerous).await;
    assert_eq!(status, 422, "{body}");
}
