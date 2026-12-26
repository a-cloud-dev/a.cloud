use acloud_core::iam::{Condition, Effect, Principal, RuleFields};
use acloud_core::testing::notices::listed;
use acloud_files::Permissions;

use crate::drive::{give, own_file, share};
use crate::everyone::set_disabled;
use crate::harness::{Env, NOTES, OTHER, activate};
use crate::manifest::manifest;
use crate::staging::stage;

pub(crate) async fn bell(env: &Env, user: i64) -> Vec<String> {
    let listed = listed(&env.cloud.base, user, None).await.unwrap();
    listed
        .into_iter()
        .map(|one| format!("{} {} {}", one.app, one.title, one.href.unwrap_or_default()))
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn only_people_who_may_see_what_it_is_about_are_told() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    let send: &[&str] = &["notify", "shared", "p1", "", &ada, &bob];

    let alone = env.notes(&[&["register", "page", "p1"], send]).await;
    assert_eq!(alone[1], "ok:1", "{alone:?}");
    assert!(bell(&env, env.bob).await.is_empty());

    let shared = env
        .notes(&[&["grant", "page", "p1", &bob, "read"], send])
        .await;

    assert_eq!(shared[1], "ok:2", "{shared:?}");
    assert_eq!(
        bell(&env, env.bob).await,
        [format!(
            "{NOTES} P1 is shared with you /apps/{NOTES}/pages/p1"
        )]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_notification_follows_the_transaction_its_key_and_its_withdrawal() {
    let env = Env::new().await;
    let ada = env.ada.to_string();
    let send: &[&str] = &["notify", "shared", "p1", "state", &ada];
    env.notes(&[&["register", "page", "p1"], &["begin"], send, &["rollback"]])
        .await;
    assert!(bell(&env, env.ada).await.is_empty());

    env.notes(&[&["begin"], send, &["commit"], send]).await;
    assert_eq!(bell(&env, env.ada).await.len(), 1);

    let withdrawn = env.notes(&[&["withdraw", "p1"]]).await;

    assert_eq!(withdrawn, ["ok:"]);
    assert!(bell(&env, env.ada).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_undeclared_kind_and_a_notification_about_nothing_are_invalid() {
    let env = Env::new().await;
    let ada = env.ada.to_string();

    let lines = env
        .notes(&[
            &["register", "page", "p1"],
            &["notify", "other", "p1", "", &ada],
            &["notify", "shared", "", "", &ada],
        ])
        .await;

    assert!(lines[1].starts_with("err:invalid:"), "{lines:?}");
    assert!(lines[2].starts_with("err:invalid:"), "{lines:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_switches_the_notifications_of_an_app_off_and_on_again() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    let send: &[&str] = &["notify", "shared", "p1", "", &ada, &bob];
    let settings = &env.cloud.notifications;
    let listed = settings.enabled_apps(env.bob).await.unwrap();
    assert!(listed.contains(&(NOTES.to_owned(), true)), "{listed:?}");

    settings.set_enabled(env.bob, NOTES, false).await.unwrap();
    env.notes(&[
        &["register", "page", "p1"],
        &["grant", "page", "p1", &bob, "read"],
        send,
    ])
    .await;

    let listed = settings.enabled_apps(env.bob).await.unwrap();
    assert!(listed.contains(&(NOTES.to_owned(), false)), "{listed:?}");
    assert!(bell(&env, env.bob).await.is_empty());
    assert_eq!(bell(&env, env.ada).await.len(), 1);

    settings.set_enabled(env.bob, NOTES, true).await.unwrap();
    env.notes(&[send]).await;
    assert_eq!(bell(&env, env.bob).await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_choice_survives_an_update_and_an_app_without_notices_is_not_listed() {
    let env = Env::new().await;
    let settings = &env.cloud.notifications;
    settings.set_enabled(env.bob, NOTES, false).await.unwrap();
    let mut silent = manifest();
    silent["notifications"] = serde_json::json!({});

    let newer = stage(&env.cloud, NOTES, "2.0.0", &manifest()).await;
    let quiet = stage(&env.cloud, OTHER, "2.0.0", &silent).await;
    activate(&env.cloud, &[newer.unwrap(), quiet.unwrap()]).await;

    let listed = settings.enabled_apps(env.bob).await.unwrap();
    assert_eq!(
        listed,
        [("files".to_owned(), true), (NOTES.to_owned(), false)]
    );
    assert!(settings.set_enabled(env.bob, OTHER, false).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn only_people_who_may_open_a_file_are_told_about_it() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    let node = own_file(&env, env.ada, "plan.pdf").await;
    let about = format!("files.entry/{node}");
    let send: &[&str] = &["notify", "shared", &about, "", &ada, &bob];

    assert_eq!(env.notes(&[send]).await, ["err:not-found:"]);
    give(&env, env.ada, node, false).await.unwrap();
    assert_eq!(env.notes(&[send]).await, ["ok:1"]);
    assert!(bell(&env, env.bob).await.is_empty());

    let shared = share(&env, node, Permissions::READ).await;
    assert_eq!(env.notes(&[send]).await, ["ok:2"]);
    let told = bell(&env, env.bob).await;
    assert_eq!(told.iter().filter(|one| one.starts_with(NOTES)).count(), 1);
    set_disabled(&env, true).await;
    assert_eq!(env.notes(&[send]).await, ["ok:1"]);
    set_disabled(&env, false).await;

    env.cloud.shares().delete(env.ada, shared).await.unwrap();
    assert_eq!(env.notes(&[send]).await, ["ok:1"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_is_not_told_to_everyone_and_foreign_numbers_tell_nothing() {
    let env = Env::new().await;
    let ada = env.ada.to_string();
    let mine = own_file(&env, env.ada, "plan.pdf").await;
    let theirs = own_file(&env, env.bob, "secret.pdf").await;
    give(&env, env.ada, mine, false).await.unwrap();
    let [mine, theirs] = [mine, theirs].map(|node| format!("files.entry/{node}"));

    let lines = env
        .notes(&[
            &["notify", "shared", &mine, "", "everyone"],
            &["notify", "shared", &theirs, "", &ada],
            &["notify", "shared", "files.entry/999999", "", &ada],
        ])
        .await;

    assert!(lines[0].starts_with("err:invalid:"), "{lines:?}");
    assert_eq!(lines[1..], ["err:not-found:", "err:not-found:"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_that_keeps_a_group_from_files_keeps_its_people_from_hearing_of_one() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    let node = own_file(&env, env.ada, "plan.pdf").await;
    give(&env, env.ada, node, false).await.unwrap();
    share(&env, node, Permissions::READ).await;
    let group = acloud_core::testing::groups::create(&env.cloud, "Outside")
        .await
        .unwrap()
        .id;
    acloud_core::testing::groups::set_members(&env.cloud, group, &[env.bob])
        .await
        .unwrap();
    let about = format!("files.entry/{node}");
    let send: &[&str] = &["notify", "shared", &about, "", &ada, &bob];
    assert_eq!(env.notes(&[send]).await, ["ok:2"]);

    let keeps_out = RuleFields {
        name: "Nothing from Files".to_owned(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".to_owned()],
        principal: Some(Principal::Group(group)),
        scope: None,
        condition: Condition::Always,
        enabled: true,
    };
    env.cloud
        .iam
        .create_rule(&env.cloud.by(env.ada), &keeps_out)
        .await
        .unwrap();

    assert!(
        env.cloud
            .files()
            .find(env.bob, node)
            .await
            .is_ok_and(|entry| !entry.permissions.allows(Permissions::READ))
    );
    assert_eq!(env.notes(&[send]).await, ["ok:1"]);
}
