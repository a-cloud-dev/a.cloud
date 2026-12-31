use acloud_core::testing::pending_rights as pending;
use acloud_core::testing::plugin_sql as stmt;
use acloud_rights::resources::{Change, ClaimedEvent, Grantee, Resource, Touched, sweep_kept};
use sqlx::{Connection, PgConnection};

use crate::harness::{Env, NOTES, OTHER};
use crate::lists::acting;
use crate::walls::login_as;

const PAGE: (&str, &str) = ("page", "p");
const NO_PRIVILEGE: &str = "42501";
const CHANGED_MEANWHILE: &str = "40001";

async fn env() -> Env {
    let env = Env::migrated().await;
    env.migrate(OTHER).await;
    for (plugin, tenant) in [(NOTES, "main"), (NOTES, "beta"), (OTHER, "main")] {
        let add: &[&[&str]] = &[&["x", stmt::ADD_NOTE, tenant]];
        env.run(plugin, env.ada, tenant, add).await;
    }
    env
}

async fn shared_with_bob(env: &Env) -> String {
    let by = acting(env, env.ada, "main");
    let ways = &env.capabilities.resources;
    let asker = ways.asker(&by).await.unwrap();
    let mut change = Change::default();
    let mut tx = ways.db().begin().await.unwrap();
    let before = ways.state_on(&mut tx, &by, PAGE).await.unwrap();
    let done = ways.register_on(&mut tx, &by, asker, PAGE).await.unwrap();
    change.note(&by, done);
    let read = ["read".to_owned()];
    let to = (Grantee::User(env.bob), &read[..]);
    let (_, done) = ways.share_on(&mut tx, &by, asker, PAGE, to).await.unwrap();
    change.note(&by, done);
    let after = ways.state_on(&mut tx, &by, PAGE).await.unwrap();
    tx.rollback().await.unwrap();
    change.resources.push(Touched {
        kind: PAGE.0.to_owned(),
        id: PAGE.1.to_owned(),
        before,
        after,
        ..Touched::default()
    });
    ways.keep(&by, &change).await.unwrap()
}

async fn bob_reads(env: &Env) -> bool {
    let theirs = acting(env, env.bob, "main");
    let page = Resource {
        owner: NOTES.to_owned(),
        kind: PAGE.0.to_owned(),
        id: PAGE.1.to_owned(),
    };
    let ways = &env.capabilities.resources;
    ways.check(&theirs, &page, "read").await.unwrap()
}

async fn apply(connection: &mut PgConnection, token: &str) -> Option<String> {
    pending::apply_rights(connection, token).await
}

#[tokio::test(flavor = "multi_thread")]
async fn rights_kept_for_an_app_take_effect_once_and_with_its_commit() {
    let env = env().await;
    let token = shared_with_bob(&env).await;
    let mut login = login_as(&env, NOTES, "main").await;
    assert!(!bob_reads(&env).await);

    let mut tx = login.begin().await.unwrap();
    assert_eq!(apply(&mut tx, &token).await, None);
    assert!(!bob_reads(&env).await);
    tx.rollback().await.unwrap();
    assert!(!bob_reads(&env).await);

    assert_eq!(apply(&mut login, &token).await, None);
    assert!(bob_reads(&env).await);
    let again = apply(&mut login, &token).await;
    assert_eq!(again.as_deref(), Some(NO_PRIVILEGE));
}

#[tokio::test(flavor = "multi_thread")]
async fn rights_kept_for_an_app_are_refused_to_every_other_login_and_token() {
    let env = env().await;
    let token = shared_with_bob(&env).await;

    for (plugin, tenant, asked) in [
        (OTHER, "main", token.as_str()),
        (NOTES, "beta", token.as_str()),
        (NOTES, "main", "guessed"),
    ] {
        let mut login = login_as(&env, plugin, tenant).await;
        let refused = apply(&mut login, asked).await;
        assert_eq!(refused.as_deref(), Some(NO_PRIVILEGE), "{plugin} {tenant}");
    }

    assert!(!bob_reads(&env).await);
    assert_eq!(pending::waiting_rights(&env.cloud.db).await.unwrap(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_login_reaches_neither_the_waiting_rights_nor_the_writer() {
    let env = env().await;
    shared_with_bob(&env).await;
    let mut login = login_as(&env, NOTES, "main").await;

    for text in [
        "SELECT token FROM public.plugin_rights_pending",
        "SELECT acloud_plugin_host.write_rights('notes', 'main', '{}')",
        "SELECT acloud_plugin_host.resource_state('notes', 'main', 'page', 'p')",
    ] {
        let refused = pending::statement(&mut login, text).await;
        let said = format!("{refused:?}");
        assert!(said.contains("permission denied"), "{text}: {said}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn rights_that_changed_in_between_fail_the_commit() {
    let env = env().await;
    let token = shared_with_bob(&env).await;
    let by = acting(&env, env.ada, "main");
    let ways = &env.capabilities.resources;
    ways.register(&by, PAGE.0, PAGE.1).await.unwrap();
    let mut login = login_as(&env, NOTES, "main").await;

    let lost = apply(&mut login, &token).await;

    assert_eq!(lost.as_deref(), Some(CHANGED_MEANWHILE));
    assert!(!bob_reads(&env).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn rights_nobody_applied_in_time_are_refused_and_swept() {
    let env = env().await;
    let token = shared_with_bob(&env).await;
    let mut login = login_as(&env, NOTES, "main").await;
    let mut swept = env.cloud.db.acquire().await.unwrap();
    assert_eq!(sweep_kept(&mut swept).await.unwrap(), 0);
    pending::expire_rights(&env.cloud.db).await.unwrap();

    let late = apply(&mut login, &token).await;

    assert_eq!(late.as_deref(), Some(NO_PRIVILEGE));
    assert_eq!(sweep_kept(&mut swept).await.unwrap(), 1);
    assert!(!bob_reads(&env).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_farewell_whose_claim_is_gone_applies_nothing() {
    let env = env().await;
    let by = acting(&env, env.ada, "main");
    let mut change = Change::default();
    change.told = Some(ClaimedEvent {
        scope: "default".into(),
        event: "never".into(),
    });
    let ways = &env.capabilities.resources;
    let token = ways.keep(&by, &change).await.unwrap();
    let mut login = login_as(&env, NOTES, "main").await;

    let lost = apply(&mut login, &token).await;

    assert_eq!(lost.as_deref(), Some(CHANGED_MEANWHILE));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_that_dies_before_the_commit_applies_nothing_and_keeps_the_token() {
    let env = env().await;
    let token = shared_with_bob(&env).await;
    let mut login = login_as(&env, NOTES, "main").await;
    let process = pending::process_of(&mut login).await.unwrap();
    let mut tx = login.begin().await.unwrap();
    assert_eq!(apply(&mut tx, &token).await, None);

    let mut other = login_as(&env, NOTES, "main").await;
    pending::end_process(&mut other, process).await.unwrap();

    assert!(tx.commit().await.is_err());
    assert!(!bob_reads(&env).await);
    let mut again = login_as(&env, NOTES, "main").await;
    assert_eq!(apply(&mut again, &token).await, None);
    assert!(bob_reads(&env).await);
}
