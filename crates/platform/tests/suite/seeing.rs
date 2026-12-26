use acloud_core::capabilities::{Grantee, LiveSubject, PeopleAsked, Watcher};
use acloud_core::iam::By;
use acloud_core::plugins::{Activation, ArtifactRef, Cutover};
use acloud_core::testing::plugin_store as store;

use crate::harness::{Env, NOTES, subscription};
use crate::lists::acting;
use crate::manifest::{SUBSCRIBED, manifest};
use crate::notifications::bell;
use crate::rights_rules::{deny, watches};
use crate::search::index;
use crate::staging::stage;

async fn written_and_shared() -> Env {
    let env = Env::new().await;
    let bob = env.bob.to_string();
    env.notes(&[
        &["register", "page", "p"],
        &["grant", "page", "p", &bob, "read,write,share"],
        &["index", "e1", "p", "Zeppelin hangar"],
    ])
    .await;
    index(&env).await;
    env
}

async fn found_by_bob(env: &Env) -> String {
    let step: &[&str] = &["seek", "zeppelin", "10"];
    env.run(NOTES, env.bob, "main", &[step]).await.remove(0)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_against_reading_hides_a_thing_from_everything_that_shows_it() {
    let env = written_and_shared().await;
    let bob = env.bob.to_string();
    assert!(found_by_bob(&env).await.starts_with("ok:e1"));
    assert!(watches(&env, env.bob, "p").await);

    deny(&env, env.bob, "read").await;

    let told = env.notes(&[&["notify", "shared", "p", "", &bob]]).await;
    let theirs = acting(&env, env.bob, "main");
    let ways = &env.capabilities.resources;
    let written = ways.accessible(&theirs, "page", "write", None, 10).await;
    let by = acting(&env, env.ada, "main");
    let asked = PeopleAsked {
        kind: "page",
        id: "p",
        action: Some("write"),
        after: None,
        limit: 10,
    };
    let writers = ways.people_of(&by, asked).await.unwrap().people;
    let allowed = ways
        .allowed(&by, "page", "p", "write", std::slice::from_ref(&bob))
        .await
        .unwrap();

    assert_eq!(found_by_bob(&env).await, "ok:");
    assert_eq!(told, ["ok:0"]);
    assert!(bell(&env, env.bob).await.is_empty());
    assert!(!watches(&env, env.bob, "p").await);
    assert!(written.unwrap().resources.is_empty());
    assert!(writers.iter().all(|one| one.person != bob), "{writers:?}");
    assert!(allowed.is_empty(), "{allowed:?}");
    assert!(ways.shares(&theirs, "page", "p").await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn every_action_but_seeing_shows_nothing() {
    let env = Env::new().await;
    let by = acting(&env, env.ada, "main");
    let ways = &env.capabilities.resources;
    ways.register(&by, "page", "p").await.unwrap();
    let actions = ["write", "delete"];
    store::old_share(&env.cloud.db, NOTES, ("page", "p"), Some(env.bob), &actions)
        .await
        .unwrap();

    let theirs = acting(&env, env.bob, "main");
    let listed = ways.accessible(&theirs, "page", "write", None, 10).await;

    assert!(!watches(&env, env.bob, "p").await);
    assert!(listed.unwrap().resources.is_empty());
}

const ELSEWHERE: &str = "zzz";

async fn activate_elsewhere(env: &Env, artifact: ArtifactRef) {
    let plugins = &env.cloud.plugins;
    for (source, name) in SUBSCRIBED {
        let approved = subscription(&artifact, source, name);
        plugins
            .permissions
            .subscribe(ELSEWHERE, &approved, &By::System("test"))
            .await
            .unwrap();
    }
    plugins
        .generations
        .activate(
            &Activation {
                scope: ELSEWHERE,
                artifacts: &[artifact],
                expected_revision: plugins.generations.revision(ELSEWHERE).await.unwrap(),
                cutover: Cutover::Drain,
            },
            &By::System("test"),
        )
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn what_shows_a_thing_is_what_the_app_of_its_own_scope_declares() {
    let env = Env::new().await;
    let mut shown_by_writing = manifest();
    shown_by_writing["resources"][0]["to_see"] = "write".into();
    let other = stage(&env.cloud, NOTES, "2.0.0", &shown_by_writing)
        .await
        .unwrap();
    activate_elsewhere(&env, other).await;
    let by = acting(&env, env.ada, ELSEWHERE);
    env.capabilities
        .resources
        .register(&by, "page", "q")
        .await
        .unwrap();
    let read = ["read".to_owned()];
    env.capabilities
        .resources
        .share(&by, "page", "q", Grantee::User(env.bob), &read)
        .await
        .unwrap();
    let watcher = Watcher {
        tenant: ELSEWHERE,
        plugin: NOTES,
        user: env.bob,
    };
    let subject = LiveSubject {
        kind: "page".to_owned(),
        id: "q".to_owned(),
    };

    let watches = env
        .capabilities
        .resources
        .may_watch(watcher, &subject)
        .await;

    assert!(!watches.unwrap());
}
