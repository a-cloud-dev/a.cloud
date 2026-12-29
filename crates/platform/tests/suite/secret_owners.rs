use std::time::Duration;

use acloud_core::testing::holds::audit_details;
use acloud_core::testing::plugin_secrets;
use acloud_core::testing::plugin_store as store;
use acloud_platform::secrets::NewSecret;
use acloud_rights::Error as CapabilityError;
use acloud_runtime::Identity;
use futures_util::future::join_all;

use crate::connection_secrets::{AT, PLACE, VALUE, connecting, opened};
use crate::harness::{Env, NOTES};

const OTHER_VALUE: &str = "another long password";

async fn mine(env: &Env, person: i64, name: &str, value: &str) -> String {
    let step = ["secret-set-mine", name, value, PLACE];
    env.as_user(person, &step).await
}

async fn ours(env: &Env, name: &str) -> String {
    let step = ["secret-set", name, OTHER_VALUE, PLACE];
    env.as_user(env.ada, &step).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_is_replaced_only_by_its_owner() {
    let env = connecting().await;
    assert_eq!(mine(&env, env.ada, "box", VALUE).await, "ok:");
    assert_eq!(ours(&env, "shared").await, "ok:");

    let by_bob = mine(&env, env.bob, "box", OTHER_VALUE).await;
    let by_the_app = ours(&env, "box").await;
    let of_the_app = mine(&env, env.bob, "shared", VALUE).await;
    let of_an_administrator = mine(&env, env.bob, "key", VALUE).await;

    for refused in [by_bob, by_the_app, of_the_app, of_an_administrator] {
        assert!(refused.starts_with("err:conflict:"), "{refused}");
    }
    assert_eq!(opened(&env, "box", AT).await.as_deref(), Some(VALUE));
    assert_eq!(mine(&env, env.ada, "box", OTHER_VALUE).await, "ok:");
    assert_eq!(opened(&env, "box", AT).await.as_deref(), Some(OTHER_VALUE));
    env.done(env.ada, &["secret-remove", "box"]).await;
    assert_eq!(mine(&env, env.bob, "box", VALUE).await, "ok:");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_is_removed_only_by_its_owner() {
    let env = connecting().await;
    assert_eq!(mine(&env, env.ada, "box", VALUE).await, "ok:");
    let remove: &[&str] = &["secret-remove", "box"];
    let take: &[&str] = &["secret-set-mine", "box", OTHER_VALUE, PLACE];
    let share: &[&str] = &["secret-set", "box", OTHER_VALUE, PLACE];
    let mut by_a_job = env.invocation(NOTES, env.ada, "main", &[remove]);
    by_a_job.caller.identity = Identity::Service(NOTES.into());

    let by_a_job = env.call(by_a_job, Duration::from_secs(30)).await.unwrap();
    let begin: &[&str] = &["begin"];
    let taken = [begin, remove, take, &["commit"]];
    let taken = env.run(NOTES, env.bob, "main", &taken).await;
    let shared = [begin, remove, share, &["commit"]];
    let shared = env.run(NOTES, env.bob, "main", &shared).await;

    for refused in [&by_a_job[0], &taken[1], &taken[2], &shared[1], &shared[2]] {
        assert!(refused.starts_with("err:conflict:"), "{refused}");
    }
    assert_eq!(opened(&env, "box", AT).await.as_deref(), Some(VALUE));
    env.done(env.ada, remove).await;
    assert_eq!(opened(&env, "box", AT).await, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_database_itself_removes_a_key_only_for_its_owner() {
    let env = connecting().await;
    assert_eq!(mine(&env, env.ada, "box", VALUE).await, "ok:");
    assert_eq!(ours(&env, "shared").await, "ok:");
    let db = &env.cloud.db;

    for by in [Some(env.bob), None] {
        let removed = plugin_secrets::drop_secret(db, (NOTES, "box"), by).await;
        assert!(removed.is_err(), "{by:?}");
    }

    assert_eq!(opened(&env, "box", AT).await.as_deref(), Some(VALUE));
    for (name, by) in [
        ("box", Some(env.ada)),
        ("shared", Some(env.bob)),
        ("none", None),
    ] {
        plugin_secrets::drop_secret(db, (NOTES, name), by)
            .await
            .unwrap();
        assert_eq!(opened(&env, name, AT).await, None);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn one_transaction_gives_a_name_one_owner() {
    let env = connecting().await;
    let begin: &[&str] = &["begin"];
    let shared: &[&str] = &["secret-set", "box", VALUE, PLACE];
    let own: &[&str] = &["secret-set-mine", "box", VALUE, PLACE];
    let remove: &[&str] = &["secret-remove", "box"];

    let steps = [begin, shared, own, remove, own, &["commit"]];
    let lines = env.run(NOTES, env.ada, "main", &steps).await;

    assert!(lines[2].starts_with("err:conflict:"), "{lines:?}");
    assert_eq!(lines[3..], ["ok:", "ok:", "ok:"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_administrator_does_not_take_over_the_key_of_a_person() {
    let env = connecting().await;
    let host = "api.example.test";
    env.done(env.ada, &["secret-set", "key", VALUE, host]).await;
    plugin_secrets::give_secret(&env.cloud.db, "key", env.bob)
        .await
        .unwrap();
    let typed = NewSecret {
        value: OTHER_VALUE.to_owned(),
        host: host.to_owned(),
    };
    let secrets = &env.capabilities.secrets;
    let by = env.cloud.by(env.ada);
    let at = ("main", NOTES, "key");

    let refused = secrets.administer(at, Some(&typed), &by).await;

    assert!(matches!(refused, Err(CapabilityError::Conflict(_))));
    secrets.administer(at, None, &by).await.unwrap();
    secrets.administer(at, Some(&typed), &by).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn of_two_people_at_once_one_gets_the_name() {
    let env = connecting().await;
    for round in 0..10 {
        let name = format!("box:{round}");
        let both = [env.ada, env.bob].map(|person| mine(&env, person, &name, VALUE));

        let lines = join_all(both).await;

        let kept = lines.iter().filter(|line| *line == "ok:").count();
        assert_eq!(kept, 1, "{lines:?}");
        let refused = lines
            .iter()
            .filter(|line| line.starts_with("err:conflict:"));
        assert_eq!(refused.count(), 1, "{lines:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_at_once_do_not_pass_the_limits() {
    let env = connecting().await;
    for (person, most) in [(Some(env.bob), 20), (None, 200)] {
        plugin_secrets::fill_secrets(&env.cloud.db, NOTES, (PLACE, person), most - 1)
            .await
            .unwrap();
    }
    let names: Vec<String> = (0..6).map(|number| format!("new{number}")).collect();
    let app: Vec<String> = (0..6).map(|number| format!("app{number}")).collect();

    let personal = join_all(names.iter().map(|name| mine(&env, env.bob, name, VALUE))).await;
    let shared = join_all(app.iter().map(|name| ours(&env, name))).await;

    for lines in [personal, shared] {
        let kept = lines.iter().filter(|line| *line == "ok:").count();
        assert_eq!(kept, 1, "{lines:?}");
    }
    let rows = plugin_secrets::secret_rows(&env.cloud.db).await.unwrap();
    assert_eq!(rows.len(), 220);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_key_of_a_person_leaves_one_line_when_set_replaced_and_removed() {
    let env = connecting().await;
    mine(&env, env.bob, "box:7", VALUE).await;
    mine(&env, env.bob, "box:7", OTHER_VALUE).await;
    mine(&env, env.ada, "box:7", VALUE).await;
    for _ in 0..2 {
        env.done(env.bob, &["secret-remove", "box:7"]).await;
    }
    ours(&env, "shared").await;

    for action in ["set", "replace", "remove"] {
        let action = format!("component.secret_of_person.{action}");
        let lines = audit_details(&env.cloud.db, &action).await.unwrap();
        assert_eq!(lines.len(), 1, "{action} {lines:?}");
        assert!(lines[0].contains("box:7"), "{lines:?}");
    }
    let audit = store::audit_text(&env.cloud.db).await.unwrap();
    for hidden in [VALUE, OTHER_VALUE, "shared"] {
        assert!(!audit.contains(hidden), "{hidden}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn keys_for_connections_go_when_the_app_is_removed() {
    let env = connecting().await;
    assert_eq!(mine(&env, env.bob, "box:7", VALUE).await, "ok:");
    assert_eq!(ours(&env, "relay").await, "ok:");
    let step = ["secret-set", "key", VALUE, "api.example.test"];
    env.done(env.ada, &step).await;

    env.remove(NOTES).await;

    let left = plugin_secrets::secret_rows(&env.cloud.db).await.unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].1, "api.example.test");
}
