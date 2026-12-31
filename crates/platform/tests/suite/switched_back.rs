use acloud_apps::management::{Withdraw, hand_back, stop};
use acloud_apps::{Cutover, Expected, To};
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_people::managers::Ability;

use crate::harness::SCOPE;
use crate::widening::{by_key, digest_of, key, of_app, started};
use crate::widening_versions::{WIDE, heard, installed, today, wider_versions};

const GRANTED: [&str; 3] = ["a permission", "an address", "a port"];
const APPROVES: [Ability; 2] = [Ability::WriteApps, Ability::ApproveApps];

async fn standing(cloud: &Cloud) -> (i64, i64) {
    let mut c = cloud.connection().await.unwrap();
    let found = acloud_apps::standing(&mut c, SCOPE).await.unwrap();
    (found.revision, found.active.unwrap())
}

async fn back_to(cloud: &Cloud, generation: i64, by: &By<'_>) -> String {
    let (revision, _) = standing(cloud).await;
    let (to, expected) = (To::Generation(generation), Expected::Revision(revision));
    of_app(
        committed(cloud, async |tx| {
            acloud_apps::switch(tx, SCOPE, to, expected, Cutover::Drain, by)
                .await
                .map(drop)
        })
        .await,
    )
}

async fn grants(cloud: &Cloud) -> Vec<String> {
    let mut c = cloud.connection().await.unwrap();
    let all = acloud_apps::granted(&mut c, SCOPE).await.unwrap();
    let mut own: Vec<_> = all
        .into_iter()
        .filter(|grant| grant.plugin == WIDE)
        .map(|grant| format!("{} {:?}", grant.capability, grant.resource))
        .collect();
    own.sort();
    own
}

async fn is_heard(cloud: &Cloud, name: &str) -> bool {
    let artifact = acloud_apps::ArtifactRef::new(WIDE, digest_of(cloud, WIDE).await);
    let mut c = cloud.connection().await.unwrap();
    let all = acloud_apps::subscriptions(&mut c, SCOPE, &[artifact]).await;
    all.unwrap()
        .iter()
        .any(|one| one.name == name && one.approved)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_earlier_version_that_may_more_needs_an_approval() {
    let (env, writes) = started().await;
    let approves = key(&env, &APPROVES).await;
    let (by, approving) = (by_key(&env.cloud, &writes), by_key(&env.cloud, &approves));
    for (what, next) in wider_versions() {
        installed(&env.cloud, &next, &approving).await.unwrap();
        let (_, wider) = standing(&env.cloud).await;
        installed(&env.cloud, &today("Look"), &approving)
            .await
            .unwrap();
        let (_, last) = standing(&env.cloud).await;
        let allowed = grants(&env.cloud).await;

        let answer = back_to(&env.cloud, wider, &by).await;

        let is_granted = GRANTED.contains(&what);
        let expected = if is_granted {
            "let through"
        } else {
            "needs_approval"
        };
        assert_eq!(answer, expected, "{what}");
        assert_eq!(grants(&env.cloud).await, allowed, "{what}");
        assert_eq!(back_to(&env.cloud, last, &by).await, "let through");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_switch_back_a_new_version_is_measured_by_the_active_one() {
    let (env, writes) = started().await;
    let (_, first) = standing(&env.cloud).await;
    let mut wide = wider_versions().into_iter();
    let (_, wide) = wide.find(|(what, _)| *what == "a file kind").unwrap();
    let approves = key(&env, &APPROVES).await;
    let approving = by_key(&env.cloud, &approves);
    let by = by_key(&env.cloud, &writes);
    installed(&env.cloud, &wide, &approving).await.unwrap();

    assert_eq!(back_to(&env.cloud, first, &by).await, "let through");

    let again = installed(&env.cloud, &wide, &by).await;
    assert_eq!(of_app(again), "needs_approval");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_event_withdrawn_in_an_emergency_stays_withdrawn_in_every_version() {
    let (env, writes) = started().await;
    let (by, ada) = (by_key(&env.cloud, &writes), env.cloud.by(env.ada));
    let (_, first) = standing(&env.cloud).await;
    installed(&env.cloud, &today("Look"), &by).await.unwrap();
    let event = heard(
        &digest_of(&env.cloud, WIDE).await,
        ("platform", "file.changed"),
    );
    committed(&env.cloud, async |tx| {
        stop(tx, Withdraw::Event(&event), "a test", &ada).await?;
        hand_back(tx, WIDE, &ada).await
    })
    .await
    .unwrap();

    assert_eq!(back_to(&env.cloud, first, &by).await, "let through");

    assert_ne!(digest_of(&env.cloud, WIDE).await, event.consumer_digest);
    assert!(!is_heard(&env.cloud, "file.changed").await);
}
