use std::collections::BTreeMap;

use acloud_core::testing::aging::age_work;
use acloud_core::testing::groups::{create, set_members};
use acloud_platform::Claim;

use crate::drive::{by, file, give, own_file, root};
use crate::harness::{Env, NOTES, SCOPE};
use crate::reading_feed::allow;
use crate::work::{now, waiting};

async fn helped(env: &Env) -> Vec<String> {
    let claim = Claim {
        by: "worker-general",
        now: now(),
        running: &BTreeMap::new(),
        per_plugin: 100,
        limit: 100,
        helped: &[NOTES.to_owned()],
    };
    let found = env.capabilities.work.claim(SCOPE, claim).await.unwrap();
    let of_notes = found.into_iter().filter(|one| one.plugin == NOTES);
    of_notes.map(|one| one.name).collect()
}

async fn passes(env: &Env, seconds: i64) {
    env.capabilities.prepare_work(SCOPE, now()).await.unwrap();
    age_work(&env.cloud.db, seconds).await.unwrap();
}

async fn assert_a_repeat_keeps_its_age(env: &Env, name: &str, happens: impl AsyncFn(usize)) {
    happens(0).await;
    passes(env, 40).await;
    happens(1).await;
    assert_eq!(helped(env).await, [""; 0], "{name} is too young");
    passes(env, 21).await;
    assert_eq!(helped(env).await, [name]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_job_that_is_asked_for_again_and_again_is_helped_all_the_same() {
    let env = Env::new().await;

    assert_a_repeat_keeps_its_age(&env, "digest", async |_| {
        let asked = env.notes(&[&["enqueue", "digest", "1", "week", ""]]).await;
        assert_eq!(asked, ["ok:"]);
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_group_that_changes_again_and_again_is_told_all_the_same() {
    let env = Env::new().await;
    let pilots = create(&env.cloud, "Pilots").await.unwrap().id;

    assert_a_repeat_keeps_its_age(&env, "group.changed", async |turn| {
        let member = [env.ada, env.bob][turn];
        set_members(&env.cloud, pilots, &[member]).await.unwrap();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_changes_again_and_again_is_told_all_the_same() {
    let env = Env::new().await;
    let top = root(&env, env.ada).await;
    let chosen = own_file(&env, env.ada, "chosen.txt").await;
    give(&env, env.ada, chosen, false).await.unwrap();
    passes(&env, 0).await;

    assert_a_repeat_keeps_its_age(&env, "file.changed", async |turn| {
        file(&env, env.ada, top, "chosen.txt", ["two", "three"][turn]).await;
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_right_to_read_that_ends_again_and_again_is_told_all_the_same() {
    let env = Env::new().await;

    assert_a_repeat_keeps_its_age(&env, "reading.ended", async |_| {
        allow(&env, env.ada, false).await;
        let gifts = &env.capabilities.gifts;
        gifts
            .take_reading_back(by(env.ada), &Default::default())
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_job_that_is_put_off_waits_for_its_new_time() {
    let env = Env::new().await;
    let later = (now() + 3_600_000_000).to_string();
    env.notes(&[&["enqueue", "digest", "1", "week", ""]]).await;
    passes(&env, 40).await;

    env.notes(&[&["enqueue", "digest", "2", "week", &later]])
        .await;

    assert!(waiting(&env, now()).await.is_empty());
}
