use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::testing::plugin_work::work_errors;
use serde_json::{Value, json};

use crate::component_http::fixtures::Fixture;
use crate::component_http::store_world::{Release, Shelf, confirming, release};
use crate::component_http::world::World;
use crate::support;

const LISTENER: &str = "worker-listener";
const SENDER: &str = "chain-tail";
const REMOVALS: &str = "[[subscriptions]]\nsource = \"platform\"\nname = \"person.removed\"\n";
const ALARMS: &str = "[[subscriptions]]\nsource = \"platform\"\nname = \"collection.alarm\"\n";
const NOTES: &str = "[[subscriptions]]\nsource = \"chain-tail\"\nname = \"note.written\"\n\
    [peers]\noptional = [\"chain-tail\"]\n";
const WRITES_NOTES: &str = "[[events]]\nname = \"note.written\"\nsubject = \"note\"\n\
    text = \"A note was written\"\n";

fn listener(version: &'static str, sections: &'static str) -> Release {
    Release {
        scopes: "",
        sections,
        ..release(LISTENER, version, Fixture::Hang)
    }
}

fn sender() -> Release {
    Release {
        sections: WRITES_NOTES,
        ..release(SENDER, "1.0.0", Fixture::Tail)
    }
}

async fn stocked(releases: &[Release]) -> (World, Shelf) {
    let world = World::new().await;
    let shelf = Shelf::open().await;
    shelf.publish(releases);
    world.subscribe(&shelf).await;
    (world, shelf)
}

async fn assert_hears_a_removal(world: &World, name: &str, times: usize) {
    let account = support::member(&world.app, name, false).await;
    let cloud = world.app.resolve::<Cloud>().await;
    cloud.users.delete(account.user.id).await.expect("delete");
    let heard = async {
        loop {
            world.app.tick("plugin-work").await.expect("the tick");
            let errors = work_errors(&cloud.db, LISTENER).await.expect("errors");
            if errors.len() >= times {
                return errors;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let errors = tokio::time::timeout(Duration::from_secs(10), heard)
        .await
        .expect("the event arrives");
    assert_eq!(errors[0], "heard person.removed from platform");
}

fn only(offer: &Value) -> &Value {
    let list = offer["subscriptions"].as_array().expect("subscriptions");
    assert_eq!(list.len(), 1, "{offer}");
    &list[0]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_install_approves_what_was_shown_and_the_event_arrives() {
    let (world, _shelf) = stocked(&[listener("1.0.0", REMOVALS)]).await;
    let offer = world.offer(LISTENER).await;
    assert_eq!(offer["blocked"], Value::Null, "{offer}");
    let shown = only(&offer);
    assert_eq!(shown["isAvailable"], true);
    assert_eq!(shown["title"], "Learn when a person is removed");

    let (status, body) = world.take(LISTENER, confirming(&offer)).await;
    assert_eq!(status, 302, "{body}");

    assert_hears_a_removal(&world, "leaving", 1).await;
    let found = world
        .page(&format!("/admin/apps/{LISTENER}"), "admin/App", "app")
        .await;
    assert_eq!(found["subscriptions"][0]["title"], shown["title"]);
    let audit = world
        .app
        .resolve::<Cloud>()
        .await
        .identity
        .audit
        .search(&Default::default(), 100)
        .await
        .expect("audit");
    assert!(
        audit
            .iter()
            .any(|event| event.action == "component.approve_subscription")
    );
}

#[tokio::test]
async fn a_list_that_differs_from_the_shown_one_is_refused() {
    let (world, _shelf) = stocked(&[listener("1.0.0", REMOVALS)]).await;
    let offer = world.offer(LISTENER).await;
    let before = world.traces().await;
    let mut without = confirming(&offer);
    without["subscriptions"] = json!([]);
    let mut other = confirming(&offer);
    other["subscriptions"][0]["name"] = json!("group.removed");
    for request in [without, other] {
        let (status, body) = world.take(LISTENER, request).await;
        assert_eq!(status, 409, "{body}");
    }
    assert_eq!(world.traces().await, before);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_update_that_hears_more_waits_for_a_person_and_going_back_keeps_approvals() {
    let (world, shelf) = stocked(&[listener("1.0.0", REMOVALS)]).await;
    world.take_offer(LISTENER).await;
    shelf.publish(&[listener(
        "2.0.0",
        "[[subscriptions]]\nsource = \"platform\"\nname = \"person.removed\"\n\
         [[subscriptions]]\nsource = \"platform\"\nname = \"group.removed\"\n",
    )]);
    world.sync().await;

    let offer = world.offer(LISTENER).await;
    assert_eq!(offer["isAskingForMore"], true, "{offer}");
    let new: Vec<_> = offer["subscriptions"]
        .as_array()
        .expect("subscriptions")
        .iter()
        .filter(|view| view["isNew"] == true)
        .map(|view| view["subscription"]["name"].clone())
        .collect();
    assert_eq!(new, ["group.removed"]);
    let mut old_list = confirming(&offer);
    old_list["subscriptions"]
        .as_array_mut()
        .expect("list")
        .retain(|one| one["name"] == "person.removed");
    let (status, body) = world.take(LISTENER, old_list).await;
    assert_eq!(status, 409, "{body}");
    world.take_offer(LISTENER).await;
    assert_hears_a_removal(&world, "leaving", 1).await;

    let path = format!("/admin/apps/{LISTENER}");
    let found = world.page(&path, "admin/App", "app").await;
    let older = &found["versions"][1];
    let back = json!({
        "digest": older["digest"],
        "expectedRevision": found["revision"],
        "permissions": [],
        "connections": [],
    });
    let (status, body) = world
        .admin_send("POST", &format!("{path}/version"), back)
        .await;
    assert_eq!(status, 302, "{body}");
    assert_hears_a_removal(&world, "leaving-too", 2).await;
}

#[tokio::test]
async fn an_event_nobody_sends_is_shown_as_not_available_and_approved_with_its_sender() {
    let (world, _shelf) = stocked(&[listener("1.0.0", NOTES), sender()]).await;
    let offer = world.offer(LISTENER).await;
    assert_eq!(only(&offer)["isAvailable"], false);
    world.take_offer(LISTENER).await;

    let offer = world.offer(SENDER).await;
    let shown = only(&offer);
    assert_eq!(shown["title"], "A note was written");
    assert_eq!(shown["subscription"]["consumer"], LISTENER);
    assert_eq!(shown["isNew"], true);
    assert_eq!(offer["isAskingForMore"], true, "{offer}");
    world.take_offer(SENDER).await;
    let found = world
        .page(&format!("/admin/apps/{LISTENER}"), "admin/App", "app")
        .await;
    assert_eq!(found["subscriptions"][0]["isAvailable"], true);
}

async fn allow(world: &World, shown: &Value, approved: bool) {
    let mut body = shown["subscription"].clone();
    body["approved"] = json!(approved);
    let (status, body) = world
        .admin_send("PUT", "/admin/plugins/components/subscriptions", body)
        .await;
    assert_eq!(status, 302, "{body}");
}

async fn remove_somebody(world: &World, name: &str) {
    let account = support::member(&world.app, name, false).await;
    let cloud = world.app.resolve::<Cloud>().await;
    cloud.users.delete(account.user.id).await.expect("delete");
}

async fn heard_after_ticks(world: &World) -> usize {
    for _ in 0..5 {
        world.app.tick("plugin-work").await.expect("the tick");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let cloud = world.app.resolve::<Cloud>().await;
    work_errors(&cloud.db, LISTENER)
        .await
        .expect("errors")
        .len()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_revoked_event_blocks_nothing_and_is_not_delivered() {
    let (world, _shelf) = stocked(&[listener("1.0.0", REMOVALS), sender()]).await;
    let offer = world.offer(LISTENER).await;
    world.take_offer(LISTENER).await;
    let shown = only(&offer);

    remove_somebody(&world, "queued").await;
    allow(&world, shown, false).await;
    world.take_offer(SENDER).await;
    remove_somebody(&world, "unheard").await;
    assert_eq!(heard_after_ticks(&world).await, 0);
    let path = format!("/admin/apps/{LISTENER}");
    let found = world.page(&path, "admin/App", "app").await;
    assert_eq!(found["subscriptions"][0]["isTurnedOff"], true);

    allow(&world, shown, true).await;
    assert_eq!(heard_after_ticks(&world).await, 0);
    assert_hears_a_removal(&world, "heard", 1).await;
    assert_eq!(heard_after_ticks(&world).await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_revoked_event_stays_off_through_an_update_until_allowed() {
    let (world, shelf) = stocked(&[listener("1.0.0", REMOVALS)]).await;
    let offer = world.offer(LISTENER).await;
    world.take_offer(LISTENER).await;
    allow(&world, only(&offer), false).await;

    shelf.publish(&[listener("2.0.0", REMOVALS)]);
    world.sync().await;
    let update = world.offer(LISTENER).await;
    assert_eq!(only(&update)["isTurnedOff"], true);
    assert_eq!(only(&update)["isNew"], false);
    world.take_offer(LISTENER).await;
    remove_somebody(&world, "unheard").await;
    assert_eq!(heard_after_ticks(&world).await, 0);

    let path = format!("/admin/apps/{LISTENER}");
    let found = world.page(&path, "admin/App", "app").await;
    let refusal = found["turnedOff"][0]["refusal"].clone();
    let allow_path = format!("{path}/allow");
    let (status, body) = world.admin_send("POST", &allow_path, refusal).await;
    assert_eq!(status, 302, "{body}");
    assert_hears_a_removal(&world, "heard", 1).await;
}

fn reminder(version: &'static str, sections: &'static str) -> Release {
    Release {
        scopes: "",
        sections,
        ..release("worker-reminder", version, Fixture::Reminder)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn an_app_with_reminders_is_installed_only_when_it_asks_for_them() {
    let (world, shelf) = stocked(&[reminder("1.0.0", "")]).await;
    let unasked = world.offer("worker-reminder").await;
    let (status, body) = world.take("worker-reminder", confirming(&unasked)).await;
    assert_eq!(status, 422, "{body}");
    assert!(body.contains("subscriptions"), "{body}");

    shelf.publish(&[reminder("1.1.0", ALARMS)]);
    world.sync().await;
    let offer = world.offer("worker-reminder").await;
    assert_eq!(only(&offer)["isAvailable"], true);
    let (status, body) = world.take("worker-reminder", confirming(&offer)).await;
    assert_eq!(status, 302, "{body}");
}
