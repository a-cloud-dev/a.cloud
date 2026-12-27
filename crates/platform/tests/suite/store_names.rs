use std::time::{Duration, Instant};

use acloud_base::rights::settle_newest;
use acloud_core::testing::plugin_store::give_store_to;
use acloud_core::testing::rights::mute_notifications;
use acloud_store::{Error, Mode, Stores};

use crate::harness::{Env, NOTES, OTHER};
use crate::withdrawal::leased;

const PROMISED: Duration = Duration::from_secs(4);
const SOMEBODY_ELSE: &str = "somebody else";

async fn has_store(stores: &Stores, plugin: &str) -> Result<bool, Error> {
    stores
        .session(plugin, "main", Mode::Write)
        .has_store()
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_store_given_to_another_publisher_is_closed_at_once() {
    let env = Env::migrated().await;
    let _rights = leased(&env).await;
    let stores = env.sql.under(env.cloud.proof.clone());
    assert!(has_store(&stores, NOTES).await.unwrap());

    give_store_to(&env.cloud.owner, NOTES, SOMEBODY_ELSE)
        .await
        .unwrap();
    settle_newest(&env.cloud.db).await.unwrap();

    let found = has_store(&stores, NOTES).await;
    assert!(matches!(found, Err(Error::Denied)), "{found:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_hears_nothing_closes_a_store_in_time() {
    let env = Env::migrated().await;
    mute_notifications(&env.cloud.owner).await.unwrap();
    let _rights = leased(&env).await;
    let stores = env.sql.under(env.cloud.proof.clone());
    assert!(has_store(&stores, NOTES).await.unwrap());

    give_store_to(&env.cloud.owner, NOTES, SOMEBODY_ELSE)
        .await
        .unwrap();

    let started = Instant::now();
    while has_store(&stores, NOTES).await.is_ok() {
        assert!(started.elapsed() < PROMISED);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let found = has_store(&stores, NOTES).await;
    assert!(matches!(found, Err(Error::Denied)), "{found:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_database_no_store_is_found() {
    let env = Env::migrated().await;
    let _rights = leased(&env).await;
    let stores = env.sql.under(env.cloud.proof.clone());
    assert!(has_store(&stores, NOTES).await.unwrap());

    env.cloud.db.close().await;
    tokio::time::sleep(PROMISED).await;

    let found = has_store(&stores, NOTES).await;
    assert!(matches!(found, Err(Error::Base(_))), "{found:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_store_made_since_is_found_at_once() {
    let env = Env::migrated().await;
    let _rights = leased(&env).await;
    let stores = env.sql.under(env.cloud.proof.clone());
    assert!(has_store(&stores, NOTES).await.unwrap());
    assert!(!has_store(&stores, OTHER).await.unwrap());

    env.migrate(OTHER).await;

    assert!(has_store(&stores, OTHER).await.unwrap());
}
