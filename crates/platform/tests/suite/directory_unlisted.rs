use acloud_apps::{Change, ComponentGrant};
use acloud_core::iam::By;
use acloud_core::testing::committed;

use crate::harness::{Env, NOTES, SCOPE};
use crate::notifications::bell;

async fn take_the_directory_away(env: &Env) {
    let grant = ComponentGrant {
        plugin: NOTES,
        capability: "acloud:platform/directory",
        resource: None,
    };
    committed(&env.cloud, async |tx| {
        acloud_apps::permit(tx, SCOPE, Change::Revoke(grant), &By::System("test")).await
    })
    .await
    .unwrap();
}

async fn tried(env: &Env, grantee: &str) -> [String; 3] {
    let member = format!("{grantee}=read");
    let mine = format!("{}=share,read", env.ada);
    let id = grantee.replace(':', "-");
    let lines = env
        .notes(&[
            &["shared", "page", &id, &mine, &member],
            &["grant", "page", "own", grantee, "read"],
            &["transfer", "page", "own", grantee],
        ])
        .await;
    lines.try_into().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_directory_nobody_becomes_known_by_being_named() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    let group = acloud_core::testing::groups::create(&env.cloud, "Pilots")
        .await
        .unwrap()
        .id;
    acloud_core::testing::groups::set_members(&env.cloud, group, &[env.bob])
        .await
        .unwrap();
    take_the_directory_away(&env).await;
    env.notes(&[&["register", "page", "own"]]).await;
    let guessed = [bob.clone(), format!("group:{group}")];
    let nobody = ["999999", "group:999999"];

    for (guessed, nobody) in guessed.iter().zip(nobody) {
        let answered = tried(&env, guessed).await;
        assert_eq!(answered[..2], tried(&env, nobody).await[..2], "{guessed}");
        assert!(answered.iter().all(|line| !line.starts_with("ok")));
    }
    let named = env.notes(&[&["lookup", &ada, &bob]]).await;
    assert_eq!(named, ["ok:Ada Lovelace"]);

    env.as_user(env.bob, &["whoami"]).await;
    let now = env.notes(&[&["grant", "page", "own", &bob, "read"]]).await;
    assert!(now[0].starts_with("ok"), "{}", now[0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_directory_an_app_names_only_people_it_met() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    take_the_directory_away(&env).await;
    let asked: &[&str] = &["lookup", &ada, &bob];

    let before = env.notes(&[asked]).await;
    env.as_user(env.bob, &["whoami"]).await;
    let after = env.notes(&[asked]).await;

    assert_eq!(before, ["ok:Ada Lovelace"]);
    assert_eq!(after, ["ok:Ada Lovelace,Bob"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_directory_a_thing_shared_with_everyone_tells_no_ids() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    take_the_directory_away(&env).await;
    env.notes(&[
        &["register", "page", "p1"],
        &["grant", "page", "p1", "everyone", "read"],
    ])
    .await;
    let asked: &[&str] = &["allowed", "page", "p1", "read", &ada, &bob];
    let paged: &[&str] = &["people", "page", "p1", "", "", "1"];
    let send: &[&str] = &["notify", "shared", "p1", "", "everyone"];

    let before = env.notes(&[asked, paged, send]).await;

    assert_eq!(before[0], format!("ok:{ada}"), "{before:?}");
    assert!(before[1].starts_with(&format!("ok:{ada}=")), "{before:?}");
    assert!(before[1].ends_with('|'), "{before:?}");
    assert_eq!(before[2], "ok:1", "{before:?}");
    assert_eq!(bell(&env, env.bob).await.len(), 1);
    env.as_user(env.bob, &["whoami"]).await;
    let after = env.notes(&[asked, send]).await;
    assert_eq!(after, [format!("ok:{ada},{bob}"), "ok:2".to_owned()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_once_shared_with_stays_known() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    let shared = env
        .notes(&[
            &["register", "page", "own"],
            &["grant", "page", "own", &bob, "read"],
        ])
        .await;
    let share = shared[1].trim_start_matches("ok:").to_owned();
    env.notes(&[&["revoke", &share]]).await;
    take_the_directory_away(&env).await;

    let named = env.notes(&[&["lookup", &ada, &bob]]).await;

    assert_eq!(named, ["ok:Ada Lovelace,Bob"]);
}
