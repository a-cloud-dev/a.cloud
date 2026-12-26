use acloud_apps::{ComponentError, ComponentGrant, Which};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, confirming, release};
use crate::component_http::world::World;

const SCANNER: &str = "scanner";
const PRINTER: &str = "printer";
const ONE: &str = "[[ports]]\nname = \"talk\"\nport = 7400\nencryption = \"always\"\n";
const OPEN: &str = "[[ports]]\nname = \"talk\"\nport = 7400\nencryption = \"later\"\n";
const TWO: &str = "[[ports]]\nname = \"talk\"\nport = 7400\nencryption = \"always\"\n\
                   [[ports]]\nname = \"plain\"\nport = 7401\nencryption = \"later\"\n";

fn part(id: &'static str, version: &'static str, sections: &'static str) -> Release {
    Release {
        sections,
        scopes: r#""acloud:platform/sql", "acloud:platform/identity", "acloud:platform/live""#,
        ..release(id, version, Fixture::Scanner)
    }
}

async fn stocked(releases: &[Release]) -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(releases);
    world.subscribe(&shelf).await;
    (world, shelf)
}

fn port_of<'a>(offer: &'a Value, port: &str) -> &'a Value {
    offer["permissions"]
        .as_array()
        .expect("permissions")
        .iter()
        .find(|view| {
            let asked = view["permission"]["capability"].as_str();
            asked.is_some_and(|name| name.starts_with("inbound"))
                && view["permission"]["resource"] == port
        })
        .expect("the port is asked for")
}

async fn may_listen(world: &World, plugin: &str, port: &str) -> bool {
    let cloud = world.app.resolve::<Cloud>().await;
    let active = acloud_apps::generation(
        &mut *cloud.connection().await.expect("generation"),
        "default",
        Which::Active,
    )
    .await
    .expect("generation")
    .expect("active");
    acloud_core::testing::rights::holds(
        &mut *cloud.connection().await.expect("capability"),
        "default",
        active.generation,
        plugin,
        "inbound",
        Some(port),
    )
    .await
    .expect("capability")
}

async fn give_up(world: &World, plugin: &str) {
    let grant =
        json!({"plugin": plugin, "capability": "inbound", "resource": "7400", "granted": false});
    let (status, body) = world
        .admin_send("PUT", "/admin/plugins/components/grants", grant)
        .await;
    assert_eq!(status, 302, "{body}");
}

async fn allow_again(world: &World, plugin: &str, capability: &str) -> (u16, String) {
    let refusal = json!({"kind": "permission", "subject": capability, "object": "7400"});
    let path = format!("/admin/apps/{plugin}/allow");
    world.admin_send("POST", &path, refusal).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_port_is_asked_for_in_plain_words_and_only_then_allowed() {
    let (world, _shelf) = stocked(&[part(SCANNER, "1.0.0", ONE)]).await;

    let offer = world.offer(SCANNER).await;

    let title = port_of(&offer, "7400")["title"].as_str().expect("a title");
    assert_eq!(title, "Accept connections from outside on port 7400");
    world.take_offer(SCANNER).await;
    assert!(may_listen(&world, SCANNER, "7400").await);
    assert!(!may_listen(&world, SCANNER, "7401").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_taken_port_is_refused_with_the_name_of_the_other_app() {
    let (world, _shelf) =
        stocked(&[part(SCANNER, "1.0.0", ONE), part(PRINTER, "1.0.0", ONE)]).await;
    let before = world.offer(PRINTER).await;
    world.take_offer(SCANNER).await;

    let offer = world.offer(PRINTER).await;

    let reason = offer["blocked"].as_str().expect("a reason");
    assert!(
        reason.contains("7400") && reason.contains("App scanner"),
        "{reason}"
    );
    let mut late = confirming(&before);
    late["expectedRevision"] = offer["revision"].clone();
    let (status, body) = world.take(PRINTER, late).await;
    assert_ne!(status, 302, "{body}");
    assert!(may_listen(&world, SCANNER, "7400").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_port_of_the_server_itself_is_never_given_to_an_app() {
    let own = "[[ports]]\nname = \"talk\"\nport = 8000\nencryption = \"always\"\n";
    let (world, _shelf) = stocked(&[part(SCANNER, "1.0.0", own)]).await;

    let offer = world.offer(SCANNER).await;

    let reason = offer["blocked"].as_str().expect("a reason");
    assert_eq!(reason, "port 8000 is already used by a.cloud");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_port_given_up_goes_to_the_next_app_and_does_not_come_back_by_itself() {
    let (world, _shelf) =
        stocked(&[part(SCANNER, "1.0.0", ONE), part(PRINTER, "1.0.0", ONE)]).await;
    world.take_offer(SCANNER).await;
    give_up(&world, SCANNER).await;

    world.take_offer(PRINTER).await;

    assert!(may_listen(&world, PRINTER, "7400").await);
    let (status, body) = allow_again(&world, SCANNER, "inbound").await;
    assert_eq!(status, 422, "{body}");
    assert!(body.contains("App printer"), "{body}");
    assert!(!may_listen(&world, SCANNER, "7400").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_update_that_adds_a_port_asks_again() {
    let (world, shelf) = stocked(&[part(SCANNER, "1.0.0", ONE)]).await;
    world.take_offer(SCANNER).await;
    shelf.publish(&[part(SCANNER, "1.1.0", ONE)]);
    world.sync().await;
    assert_eq!(world.offer(SCANNER).await["isAskingForMore"], false);

    shelf.publish(&[part(SCANNER, "2.0.0", TWO)]);
    world.sync().await;
    let offer = world.offer(SCANNER).await;

    assert_eq!(offer["isAskingForMore"], true, "{offer}");
    assert_eq!(port_of(&offer, "7400")["isNew"], false);
    assert_eq!(port_of(&offer, "7401")["isNew"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_permanent_part_and_its_ports_belong_together() {
    let (world, _shelf) = stocked(&[
        part(SCANNER, "1.0.0", ""),
        Release {
            sections: ONE,
            ..release(PRINTER, "1.0.0", Fixture::Hang)
        },
    ])
    .await;

    for id in [SCANNER, PRINTER] {
        let offer = world.offer(id).await;
        let reason = offer["blocked"].as_str().expect("a reason");
        assert!(reason.contains("[[ports]]"), "{reason}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn no_port_is_allowed_without_its_number() {
    let (world, _shelf) = stocked(&[part(SCANNER, "1.0.0", ONE)]).await;
    world.take_offer(SCANNER).await;
    let cloud = world.app.resolve::<Cloud>().await;
    let inventory = acloud_apps::releases(&mut *cloud.connection().await.expect("inventory"))
        .await
        .expect("inventory");

    for resource in [None, Some("7401"), Some("07400")] {
        let grant = ComponentGrant {
            plugin: SCANNER,
            capability: "inbound",
            resource,
        };
        let refused = committed(&cloud, async |tx| {
            acloud_apps::permit(
                tx,
                "default",
                acloud_apps::Change::Grant(grant, &inventory[0].digest),
                &By::System("test"),
            )
            .await
        })
        .await;
        assert!(
            matches!(refused, Err(ComponentError::NotDeclared)),
            "{resource:?}: {refused:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_update_that_gives_up_encryption_asks_again() {
    let (world, shelf) = stocked(&[part(SCANNER, "1.0.0", ONE)]).await;
    world.take_offer(SCANNER).await;

    shelf.publish(&[part(SCANNER, "2.0.0", OPEN)]);
    world.sync().await;
    let offer = world.offer(SCANNER).await;

    assert_eq!(offer["isAskingForMore"], true, "{offer}");
    let asked = port_of(&offer, "7400");
    assert_eq!(asked["isNew"], true);
    let title = asked["title"].as_str().expect("a title");
    assert!(title.ends_with("also without encryption"), "{title}");
    assert_eq!(offer["blocked"], Value::Null);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_port_has_one_owner_with_and_without_encryption() {
    let (world, _shelf) =
        stocked(&[part(SCANNER, "1.0.0", ONE), part(PRINTER, "1.0.0", OPEN)]).await;
    world.take_offer(SCANNER).await;

    let offer = world.offer(PRINTER).await;

    let reason = offer["blocked"].as_str().expect("a reason");
    assert!(reason.contains("App scanner"), "{reason}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_port_turned_off_stays_off_when_an_update_changes_its_encryption() {
    let (world, shelf) = stocked(&[part(SCANNER, "1.0.0", ONE)]).await;
    world.take_offer(SCANNER).await;
    give_up(&world, SCANNER).await;

    shelf.publish(&[part(SCANNER, "2.0.0", OPEN)]);
    world.sync().await;
    let offer = world.offer(SCANNER).await;
    assert_eq!(port_of(&offer, "7400")["isTurnedOff"], true, "{offer}");
    world.take_offer(SCANNER).await;

    let cloud = world.app.resolve::<Cloud>().await;
    let open =
        acloud_apps::permanent_parts(&mut *cloud.connection().await.expect("parts"), "default")
            .await
            .expect("parts");
    assert!(open.is_empty(), "{open:?}");

    let (status, body) = allow_again(&world, SCANNER, "inbound-plain").await;
    assert_eq!(status, 302, "{body}");
    let open =
        acloud_apps::permanent_parts(&mut *cloud.connection().await.expect("parts"), "default")
            .await
            .expect("parts");
    assert_eq!(open.len(), 1);
}
