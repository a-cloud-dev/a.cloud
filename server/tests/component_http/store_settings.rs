use acloud_base::Ask;
use acloud_base::audit::search;
use acloud_core::Cloud;
use app::support::Account;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_gallery::write_registry;
use crate::component_http::store_world::{Release, Shelf, confirming, release};
use crate::component_http::world::World;

const HARBOUR: &str = "harbour";
const MAIL: &str = "mail";
const SECRET: &str = "test-only-9d2f";
const HARBOUR_SETTINGS: &str = r#"
[config.instance.place]
type = "text"
required = true
name = { en = "Harbour", de = "Hafen" }
hint = { en = "Tides are shown for this place.", de = "Die Gezeiten gelten für diesen Ort." }
example = { en = "Hamburg" }
[config.instance.days]
type = "integer"
default = "7"
name = { en = "Days ahead", de = "Tage im Voraus" }
[config.instance.moon]
type = "boolean"
default = "true"
name = { en = "Show the moon", de = "Mond zeigen" }
hint = { en = "The phase of the moon stands beside each tide.", de = "Neben jeder Tide steht die Mondphase." }
[config.instance.unit]
type = "text"
default = "metre"
name = { en = "Heights in", de = "Höhen in" }
choices = [
    { value = "metre", name = { en = "Metres", de = "Metern" } },
    { value = "foot", name = { en = "Feet", de = "Fuß" } },
]
[config.instance.token]
type = "secret"
name = { en = "Token" }
"#;
const MAIL_SETTINGS: &str = r#"
[config.instance.domains]
type = "text"
default = ""
required = true
name = { en = "Domain", de = "Domain" }
hint = { en = "The part of the addresses after the @. Separate several with commas.", de = "Der Teil der Adressen nach dem @. Mehrere mit Kommas trennen." }
example = { en = "example.org" }
[config.instance.server]
type = "text"
default = ""
"#;

fn harbour() -> Release {
    Release {
        sections: HARBOUR_SETTINGS,
        ..release(HARBOUR, "1.0.0", Fixture::Tail)
    }
}

fn mail() -> Release {
    Release {
        sections: MAIL_SETTINGS,
        ..release(MAIL, "1.0.0", Fixture::Tail)
    }
}

async fn installed(app: Release) -> World {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    let id = app.id;
    shelf.publish(&[app]);
    world.subscribe(&shelf).await;
    let request = confirming(&world.offer(id).await);
    let response = world
        .app
        .post(format!("/store/apps/{id}/install"))
        .acting_as(&world.admin)
        .with_session(crate::support::confirmed())
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .json(request)
        .await;
    assert!(response.status().as_u16() < 400, "{}", response.text());
    world
}

async fn save(world: &World, account: &Account, id: &str, values: Value) -> (u16, Value) {
    let response = world
        .app
        .put(format!("/admin/plugins/{id}/component-settings"))
        .acting_as(account)
        .with_session(crate::support::confirmed())
        .header("x-acloud-zone", "admin")
        .header("accept", "application/json")
        .json(json!({ "values": values }))
        .await;
    let status = response.status().as_u16();
    let body = serde_json::from_str(&response.text()).unwrap_or_default();
    (status, body)
}

async fn prop(world: &World, path: &str, language: &str, name: &str) -> Value {
    let response = world
        .app
        .get(path)
        .acting_as(&world.admin)
        .header("x-acloud-zone", "admin")
        .header("accept-language", language)
        .await;
    response.assert_ok();
    let found = response.assert_inertia().prop(name).cloned();
    found.expect("the page has it")
}

async fn listed(world: &World, id: &str, language: &str) -> Vec<Value> {
    let app = prop(world, &format!("/admin/apps/{id}"), language, "app").await;
    app["settings"].as_array().cloned().expect("a list")
}

fn named<'a>(settings: &'a [Value], name: &str) -> &'a Value {
    settings
        .iter()
        .find(|one| one["name"] == name)
        .expect("the setting is listed")
}

#[tokio::test]
async fn an_administrator_reads_and_changes_the_settings_an_app_declares() {
    let world = installed(harbour()).await;
    let settings = listed(&world, HARBOUR, "de").await;
    assert_eq!(settings[0]["name"], "place");
    assert_eq!(settings[0]["label"], "Hafen");
    assert_eq!(settings[0]["hint"], "Die Gezeiten gelten für diesen Ort.");
    assert_eq!(settings[0]["example"], "Hamburg");
    assert_eq!(settings[0]["isMissing"], true);
    assert_eq!(named(&settings, "days")["value"], 7);
    assert_eq!(named(&settings, "moon")["value"], true);
    assert_eq!(
        named(&settings, "unit")["choices"][1],
        json!({ "value": "foot", "label": "Fuß" })
    );

    let values = json!({ "place": " Bremen ", "days": "14", "moon": false, "unit": "foot" });
    let (status, body) = save(&world, &world.admin, HARBOUR, values).await;
    assert!(status < 400, "{body}");
    let settings = listed(&world, HARBOUR, "en").await;
    assert_eq!(settings[0]["label"], "Harbour");
    assert_eq!(settings[0]["value"], "Bremen");
    assert_eq!(settings[0]["isMissing"], false);
    assert_eq!(named(&settings, "days")["value"], 14);
    assert_eq!(named(&settings, "moon")["value"], false);
    assert_eq!(named(&settings, "unit")["value"], "foot");

    let (status, body) = save(&world, &world.admin, HARBOUR, json!({ "days": "" })).await;
    assert!(status < 400, "{body}");
    let settings = listed(&world, HARBOUR, "en").await;
    assert_eq!(named(&settings, "days")["value"], 7);
}

#[tokio::test]
async fn a_wrong_value_is_named_at_its_setting_and_nothing_is_saved() {
    let world = installed(harbour()).await;
    let long = "x".repeat(5000);
    for (name, value, fault) in [
        ("place", json!("  "), "required"),
        ("place", Value::Null, "required"),
        ("place", json!(long), "long"),
        ("days", json!("1.5"), "number"),
        ("unit", json!("mile"), "choice"),
        ("moon", json!("yes"), "choice"),
        ("token", json!(SECRET), "unknown"),
        ("nothing", json!("x"), "unknown"),
    ] {
        let mut values = json!({ "days": 3 });
        values[name] = value;
        world
            .app
            .put(format!("/admin/plugins/{HARBOUR}/component-settings"))
            .acting_as(&world.admin)
            .with_session(crate::support::confirmed())
            .header("x-acloud-zone", "admin")
            .header("x-inertia", "true")
            .from("/admin/apps/harbour")
            .json(json!({ "values": values }))
            .header("accept", "text/html, application/xhtml+xml")
            .await
            .assert_invalid_messages(&[(name, fault)]);
    }
    let settings = listed(&world, HARBOUR, "en").await;
    assert_eq!(named(&settings, "days")["value"], 7);
}

#[tokio::test]
async fn only_an_administrator_changes_a_setting_and_the_trail_keeps_no_value() {
    let world = installed(harbour()).await;
    let (status, _) = save(&world, &world.member, HARBOUR, json!({ "place": "Kiel" })).await;
    assert_eq!(status, 403);
    assert_eq!(listed(&world, HARBOUR, "en").await[0]["value"], Value::Null);

    let (status, body) = save(&world, &world.admin, HARBOUR, json!({ "place": "Kiel" })).await;
    assert!(status < 400, "{body}");
    let cloud = world.app.resolve::<Cloud>().await;
    let events = search(
        &mut cloud.base.connection().await.expect("connection"),
        &Default::default(),
        &Ask::first(100),
    )
    .await
    .expect("the audit trail")
    .items;
    let traces: Vec<String> = events
        .iter()
        .filter(|event| event.action == "component.configure")
        .map(|event| format!("{:?}", event.details))
        .collect();
    assert_eq!(traces.len(), 1);
    assert!(traces[0].contains("place") && !traces[0].contains("Kiel"));
}

#[tokio::test]
async fn an_app_names_what_it_still_needs_until_it_is_entered() {
    let world = installed(mail()).await;
    let page = "/store?section=installed";
    let view = prop(&world, page, "en", "view").await;
    assert_eq!(view["apps"][0]["needs"], json!(["Domain"]));
    let installations = prop(&world, page, "en", "installations").await;
    if let Some(entry) = installations.as_array().and_then(|all| all.first()) {
        assert_eq!(entry["needs"], json!(["Domain"]));
    }
    let settings = listed(&world, MAIL, "en").await;
    assert_eq!(named(&settings, "server")["label"], "Server");

    let (status, body) = save(
        &world,
        &world.admin,
        MAIL,
        json!({ "domains": "example.org" }),
    )
    .await;
    assert!(status < 400, "{body}");
    let view = prop(&world, page, "en", "view").await;
    assert_eq!(view["apps"][0]["needs"], json!([]));
}

#[test]
#[ignore = "writes the registry that resources/e2e/app-settings.spec.ts serves"]
fn writes_the_registry_of_the_settings_browser_test() {
    write_registry(&[harbour(), mail()]);
}
