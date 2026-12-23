use std::time::Duration;

use acloud_core::plugins::ComponentGrant;
use acloud_runtime::Identity;

use crate::alarms::{FIRES, delivered, event, put};
use crate::everyone::set_disabled;
use crate::harness::{Env, NOTES, OTHER, SCOPE};
use crate::notifications::bell;
use crate::search::{found, index};

impl Env {
    async fn told(&self, about: &str, people: &[i64]) -> String {
        let people: Vec<String> = people.iter().map(ToString::to_string).collect();
        let mut step = vec!["notify", "shared", about, ""];
        step.extend(people.iter().map(String::as_str));
        let mut call = self.invocation(NOTES, self.ada, "main", &[&step]);
        call.caller.identity = Identity::Service(NOTES.into());
        let lines = self.call(call, Duration::from_secs(20)).await.unwrap();
        lines.into_iter().next().unwrap()
    }

    pub async fn own(&self, kind: &str) -> String {
        let found = self.done(self.ada, &["cols", kind]).await;
        found.split('|').next().unwrap().to_owned()
    }

    pub async fn give_bob(&self, collection: &str, role: &str) -> String {
        let bob = self.bob.to_string();
        self.done(self.ada, &["grant", collection, &bob, role])
            .await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reminder_arrives_in_the_bell_of_the_person_it_belongs_to_only() {
    let env = Env::new().await;
    let calendar = env.own("calendar").await;
    env.give_bob(&calendar, "view").await;
    put(&env, "standup", &event("standup", "")).await;
    env.capabilities.raise_alarms(FIRES + 60).await.unwrap();

    let alarms = delivered(&env, FIRES + 70).await;
    for alarm in &alarms {
        let about = format!("calendar/{}", alarm.collection);
        let person = alarm.person.parse().unwrap();
        assert_eq!(env.told(&about, &[person]).await, "ok:1");
    }

    assert_eq!(alarms.len(), 1);
    assert_eq!(bell(&env, env.ada).await.len(), 1);
    assert!(bell(&env, env.bob).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn news_about_a_calendar_reaches_whoever_can_read_it_now() {
    let env = Env::new().await;
    let both = [env.ada, env.bob];
    for kind in ["calendar", "address-book"] {
        let id = env.own(kind).await;
        let about = format!("{kind}/{id}");
        assert_eq!(env.told(&about, &both).await, "ok:1", "{kind}");

        let share = env.give_bob(&id, "view").await;
        assert_eq!(env.told(&about, &both).await, "ok:2", "{kind}");

        env.done(env.ada, &["revoke", &id, &share]).await;
        assert_eq!(env.told(&about, &both).await, "ok:1", "{kind}");
    }

    let calendar = env.own("calendar").await;
    let about = format!("calendar/{calendar}");
    env.give_bob(&calendar, "busy").await;
    assert_eq!(env.told(&about, &both).await, "ok:1");
    let mistaken = format!("address-book/{calendar}");
    assert_eq!(env.told(&mistaken, &both).await, "ok:0");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disabled_person_is_told_nothing_about_a_calendar() {
    let env = Env::new().await;
    let calendar = env.own("calendar").await;
    env.give_bob(&calendar, "edit").await;
    set_disabled(&env, true).await;

    let told = env
        .told(&format!("calendar/{calendar}"), &[env.ada, env.bob])
        .await;

    assert_eq!(told, "ok:1");
    assert!(bell(&env, env.bob).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_permission_for_calendars_nobody_is_told_about_them() {
    let env = Env::new().await;
    let calendar = env.own("calendar").await;
    let grant = ComponentGrant {
        scope: SCOPE,
        plugin: NOTES,
        capability: "acloud:platform/collections",
        resource: None,
    };
    env.cloud
        .plugins
        .revoke_component_capability(&grant, None)
        .await
        .unwrap();

    let told = env.told(&format!("calendar/{calendar}"), &[env.ada]).await;

    assert_eq!(told, "ok:0");
    assert!(bell(&env, env.ada).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn news_about_an_undeclared_kind_is_an_error_and_not_silence() {
    let env = Env::new().await;

    let told = env.told("wish/1", &[env.ada]).await;
    let indexed = env
        .as_user(env.ada, &["index", "e1", "wish/1", "A wish"])
        .await;

    for answer in [told, indexed] {
        assert!(
            answer.contains("nobody can see `wish`: declare the resource"),
            "{answer}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_entry_about_a_calendar_is_found_by_whoever_can_read_it_and_nobody_else() {
    let env = Env::new().await;
    for kind in ["calendar", "address-book"] {
        let id = env.own(kind).await;
        let about = format!("{kind}/{id}");
        let title = format!("Zeppelin {kind}");
        env.notes(&[&["index", kind, &about, &title]]).await;
        index(&env).await;
        let hits = async |user: i64| {
            let mine = env.done(user, &["seek", &title, "10"]).await;
            let everywhere = found(&env, user, &title).await;
            assert_eq!(mine.is_empty(), everywhere.is_empty(), "{kind}: {mine}");
            !mine.is_empty()
        };
        assert!(hits(env.ada).await, "{kind}");
        assert!(!hits(env.bob).await, "{kind}");

        if kind == "calendar" {
            env.give_bob(&id, "busy").await;
            assert!(!hits(env.bob).await, "{kind}");
        }
        let share = env.give_bob(&id, "view").await;
        assert!(hits(env.bob).await, "{kind}");

        env.done(env.ada, &["revoke", &id, &share]).await;
        assert!(!hits(env.bob).await, "{kind}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_that_declares_calendars_itself_keeps_its_own_rules() {
    let env = Env::new().await;
    let calendar = env.own("calendar").await;
    let about = format!("calendar/{calendar}");
    let ada = env.ada.to_string();
    let tell: &[&str] = &["notify", "shared", &about, "", &ada];

    let lines = env
        .run(
            OTHER,
            env.ada,
            "main",
            &[tell, &["register", "calendar", &calendar], tell],
        )
        .await;

    assert_eq!(lines, ["ok:0", "ok:", "ok:1"]);
}
