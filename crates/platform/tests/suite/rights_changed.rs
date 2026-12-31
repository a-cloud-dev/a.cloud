use acloud_core::iam::By;
use acloud_core::testing::{groups, pending_rights as pending};
use acloud_core::users::UserUpdate;
use acloud_rights::Error;

use crate::harness::{Env, NOTES, user};
use crate::rights_commit::{register, transaction};

async fn refused_after<F: Future<Output = ()>>(env: &Env, meanwhile: F) {
    let mut tx = transaction(env, env.ada);
    tx.begin().await.unwrap();
    tx.pend(register("p")).await.unwrap();

    meanwhile.await;
    let committed = tx.commit().await;

    assert!(
        matches!(committed, Err(Error::Conflict(_))),
        "{committed:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_network_zone_added_meanwhile_ends_what_waits() {
    let env = Env::new().await;

    refused_after(&env, async {
        pending::add_network_zone(&env.cloud.db, "attic")
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_exposure_policy_added_meanwhile_ends_what_waits() {
    let env = Env::new().await;
    pending::add_network_zone(&env.cloud.db, "attic")
        .await
        .unwrap();

    refused_after(&env, async {
        let mut c = env.cloud.db.acquire().await.unwrap();
        pending::add_exposure_policy(&mut c, NOTES, "attic")
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_group_the_asker_joins_meanwhile_ends_what_waits() {
    let env = Env::new().await;
    let group = groups::create(&env.cloud, "crew").await.unwrap().id;

    refused_after(&env, async {
        groups::set_members(&env.cloud, group, &[env.ada])
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_administrator_who_stops_being_one_meanwhile_commits_nothing() {
    let env = Env::new().await;
    user(&env.cloud, "second", "Second", true).await;

    refused_after(&env, async {
        let update = UserUpdate {
            display_name: "Ada Lovelace".into(),
            email: None,
            is_admin: false,
            is_disabled: false,
            quota_bytes: None,
        };
        env.cloud
            .users
            .update(&By::System("test"), env.ada, &update)
            .await
            .unwrap();
    })
    .await;
}
