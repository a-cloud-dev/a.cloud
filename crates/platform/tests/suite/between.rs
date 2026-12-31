use acloud_core::iam::By;
use acloud_core::testing::committed;
use std::time::Duration;

use acloud_apps::ComponentGrant;
use acloud_core::iam::{Condition, Effect, RuleFields};
use acloud_core::testing::holds::{hold_plugin_table, waiting_plugin_statements};
use acloud_core::testing::statements::READ_OF_THE_NOTES;
use acloud_core::users::UserUpdate;
use sqlx::PgPool;

use crate::harness::{Env, NOTES, SCOPE};

const PAUSE: &[&str] = &["q", READ_OF_THE_NOTES];
const PATIENCE: Duration = Duration::from_secs(20);

pub(crate) async fn around_a_change(
    env: &Env,
    user: i64,
    step: &[&str],
    change: impl Future<Output = ()>,
) -> (String, String) {
    let administrator = PgPool::connect(&env.database).await.unwrap();
    let held = hold_plugin_table(&administrator, NOTES, "notes")
        .await
        .unwrap();
    let steps = [step, PAUSE, step];
    let request = env.run(NOTES, user, "main", &steps);
    let meanwhile = async {
        let blocked = async {
            while waiting_plugin_statements(&administrator).await.unwrap() == 0 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(PATIENCE, blocked)
            .await
            .expect("the request waits between its two calls");
        change.await;
        held.rollback().await.unwrap();
    };
    let (mut lines, ()) = tokio::join!(request, meanwhile);
    assert!(lines[1].starts_with("ok:"), "{lines:?}");
    let after = lines.remove(2);
    (lines.remove(0), after)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_grant_revoked_between_two_calls_of_one_request_stops_the_second() {
    let env = Env::migrated().await;
    let grant = ComponentGrant {
        plugin: NOTES,
        capability: "acloud:platform/config",
        resource: None,
    };

    let revoke = async {
        committed(&env.cloud, async |tx| {
            acloud_apps::permit(
                tx,
                SCOPE,
                acloud_apps::Change::Revoke(grant),
                &By::System("test"),
            )
            .await
        })
        .await
        .unwrap();
    };
    let (before, after) = around_a_change(&env, env.ada, &["get", "label"], revoke).await;

    assert_eq!(
        (before.as_str(), after.as_str()),
        ("ok:none", "err:denied:")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_share_taken_back_between_two_calls_of_one_request_stops_the_second() {
    let env = Env::migrated().await;
    let bob = env.bob.to_string();
    let shared = env
        .notes(&[
            &["register", "page", "p1"],
            &["grant", "page", "p1", &bob, "read"],
        ])
        .await;
    let share = shared[1].strip_prefix("ok:").unwrap().to_owned();
    let check: &[&str] = &["check", NOTES, "page", "p1", "read"];

    let revoke = async {
        assert_eq!(env.notes(&[&["revoke", &share]]).await, ["ok:"]);
    };
    let (before, after) = around_a_change(&env, env.bob, check, revoke).await;

    assert_eq!((before.as_str(), after.as_str()), ("ok:true", "ok:false"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deny_rule_added_between_two_calls_of_one_request_holds_for_the_second() {
    let env = Env::migrated().await;
    env.notes(&[&["register", "page", "r"]]).await;
    let check: &[&str] = &["check", NOTES, "page", "r", "read"];
    let rule = RuleFields {
        name: "keep out".into(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["plugin:notes:page:read".into()],
        principal: None,
        scope: None,
        condition: Condition::Always,
        enabled: true,
    };

    let add = async {
        env.cloud
            .iam
            .create_rule(&env.cloud.by(env.ada), &rule)
            .await
            .unwrap();
    };
    let (before, after) = around_a_change(&env, env.ada, check, add).await;

    assert_eq!((before.as_str(), after.as_str()), ("ok:true", "ok:false"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_disabled_between_two_calls_of_one_request_is_out_for_the_second() {
    let env = Env::migrated().await;

    let disable = async {
        let update = UserUpdate {
            display_name: "Bob".into(),
            email: None,
            is_admin: false,
            is_disabled: true,
            quota_bytes: None,
        };
        env.cloud
            .users
            .update(&acloud_core::iam::By::System("test"), env.bob, &update)
            .await
            .unwrap();
    };
    let (before, after) = around_a_change(&env, env.bob, &["whoami"], disable).await;

    assert!(before.starts_with("ok:"), "{before}");
    assert_eq!(after, "err:denied:");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_disabled_between_two_requests_is_out_with_the_second() {
    let env = Env::new().await;
    assert!(env.as_user(env.bob, &["whoami"]).await.starts_with("ok:"));

    let update = UserUpdate {
        display_name: "Bob".into(),
        email: None,
        is_admin: false,
        is_disabled: true,
        quota_bytes: None,
    };
    env.cloud
        .users
        .update(&acloud_core::iam::By::System("test"), env.bob, &update)
        .await
        .unwrap();

    assert_eq!(env.as_user(env.bob, &["whoami"]).await, "err:denied:");
}
