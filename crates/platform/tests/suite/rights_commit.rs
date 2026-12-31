use acloud_core::testing::plugin_sql as stmt;
use acloud_platform::PlatformTransaction;
use acloud_rights::Error;
use acloud_rights::resources::{Grantee, Resource, Shared, Write};
use acloud_store::{Mode, Value};

use crate::everyone::set_disabled;
use crate::harness::{Env, NOTES};
use crate::lists::acting;

pub(crate) fn transaction(env: &Env, user: i64) -> PlatformTransaction {
    let by = acting(env, user, "main");
    let sql = env.sql.session(&by.plugin, &by.tenant, Mode::Write);
    PlatformTransaction::new(env.capabilities.clone(), by, sql)
}

pub(crate) fn register(id: &str) -> Write {
    Write::Register {
        kind: "page".into(),
        id: id.into(),
    }
}

pub(crate) fn share(id: &str, user: i64, actions: &[&str]) -> Write {
    Write::Share {
        kind: "page".into(),
        id: id.into(),
        grantee: Grantee::User(user),
        actions: actions.iter().map(|one| (*one).to_owned()).collect(),
    }
}

pub(crate) async fn reads(env: &Env, user: i64, id: &str) -> bool {
    let page = Resource {
        owner: NOTES.to_owned(),
        kind: "page".to_owned(),
        id: id.to_owned(),
    };
    let ways = &env.capabilities.resources;
    let by = acting(env, user, "main");
    ways.check(&by, &page, "read").await.unwrap()
}

async fn add_note(tx: &mut PlatformTransaction, title: &str) {
    let title = [Value::Text(title.to_owned())];
    tx.query(stmt::ADD_NOTE, &title).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn rights_and_rows_of_an_app_appear_together_at_commit() {
    let env = Env::migrated().await;
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    add_note(&mut tx, "t:held").await;
    tx.pend(register("p")).await.unwrap();
    tx.pend(share("p", env.bob, &["read"])).await.unwrap();

    assert!(!reads(&env, env.bob, "p").await);
    tx.commit().await.unwrap();

    assert!(reads(&env, env.bob, "p").await);
    assert_eq!(env.titles("main").await, "ok:t:held");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rollback_takes_the_rights_with_it_back_to_a_savepoint_or_all_of_them() {
    let env = Env::migrated().await;
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    tx.pend(register("p")).await.unwrap();
    tx.savepoint().await.unwrap();
    tx.pend(share("p", env.bob, &["read"])).await.unwrap();
    tx.rollback_to_savepoint().await.unwrap();
    tx.commit().await.unwrap();
    assert!(!reads(&env, env.bob, "p").await);
    assert!(reads(&env, env.ada, "p").await);

    tx.begin().await.unwrap();
    tx.pend(share("p", env.bob, &["read"])).await.unwrap();
    tx.rollback().await.unwrap();

    assert!(!reads(&env, env.bob, "p").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_by_somebody_else_is_told_at_the_next_call_or_fails_the_commit() {
    let env = Env::migrated().await;
    let ways = &env.capabilities.resources;
    let by = acting(&env, env.ada, "main");
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    add_note(&mut tx, "t:lost").await;
    tx.pend(register("p")).await.unwrap();
    ways.register(&by, "page", "p").await.unwrap();

    let next = tx.pend(share("p", env.bob, &["read"])).await;
    let committed = tx.commit().await;

    assert!(matches!(next, Err(Error::Conflict(_))), "{next:?}");
    assert!(
        matches!(committed, Err(Error::Conflict(_))),
        "{committed:?}"
    );
    assert!(!reads(&env, env.bob, "p").await);
    assert_eq!(env.titles("main").await, "ok:");
}

#[tokio::test(flavor = "multi_thread")]
async fn somebody_disabled_meanwhile_commits_neither_rights_nor_rows() {
    let env = Env::migrated().await;
    let ways = &env.capabilities.resources;
    let by = acting(&env, env.ada, "main");
    ways.register(&by, "page", "p").await.unwrap();
    let both = ["read".to_owned(), "share".to_owned()];
    let bob = Grantee::User(env.bob);
    ways.share(&by, "page", "p", bob, &both).await.unwrap();
    let mut tx = transaction(&env, env.bob);
    tx.begin().await.unwrap();
    add_note(&mut tx, "t:late").await;
    tx.pend(share("p", env.ada, &["read"])).await.unwrap();
    set_disabled(&env, true).await;

    let committed = tx.commit().await;

    assert!(matches!(committed, Err(Error::Denied)), "{committed:?}");
    assert_eq!(env.titles("main").await, "ok:");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_without_storage_commits_its_rights_too() {
    let env = Env::new().await;
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    tx.pend(register("p")).await.unwrap();
    tx.pend(share("p", env.bob, &["read"])).await.unwrap();
    assert!(!reads(&env, env.bob, "p").await);

    tx.commit().await.unwrap();

    assert!(reads(&env, env.bob, "p").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_share_taken_back_before_the_commit_never_exists() {
    let env = Env::migrated().await;
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    tx.pend(register("p")).await.unwrap();
    let given = tx.pend(share("p", env.bob, &["read"])).await.unwrap();
    let Shared::One(given) = given else {
        panic!("one share: {given:?}");
    };
    let again = Write::Revoke { share: given.id };
    tx.pend(again).await.unwrap();

    tx.commit().await.unwrap();

    assert!(!reads(&env, env.bob, "p").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_with_storage_unregisters_with_its_commit() {
    let env = Env::migrated().await;
    let by = acting(&env, env.ada, "main");
    let ways = &env.capabilities.resources;
    ways.register(&by, "page", "p").await.unwrap();
    let mut tx = transaction(&env, env.ada);
    tx.begin().await.unwrap();
    add_note(&mut tx, "t:gone").await;
    let gone = Write::Unregister {
        kind: "page".into(),
        id: "p".into(),
    };
    tx.pend(gone).await.unwrap();
    assert!(reads(&env, env.ada, "p").await);

    tx.commit().await.unwrap();

    assert!(!reads(&env, env.ada, "p").await);
    assert_eq!(env.titles("main").await, "ok:t:gone");
}
