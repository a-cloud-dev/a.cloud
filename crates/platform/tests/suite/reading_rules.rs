use std::time::Duration;

use acloud_core::iam::{self, Condition, Effect, RuleFields};
use acloud_core::testing::groups;

use crate::drive::{file, root};
use crate::harness::Env;
use crate::reading_feed::{allow, since};
use crate::watch::{heard_at, now};

const JOIN: &str = "INSERT INTO group_members (group_id, user_id) VALUES ($1, $2)";
const A_MINUTE_PASSES: &str = "UPDATE plugin_kind_grants SET compare_at = compare_at - 61000000;
    UPDATE plugin_kind_wanted SET due_at = due_at - 61000000";

fn denial(person: i64, name: &str) -> RuleFields {
    RuleFields {
        name: name.into(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".to_owned()],
        principal: Some(iam::Principal::User(person)),
        scope: None,
        condition: Condition::Always,
        enabled: true,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn later_changes_do_not_push_the_comparison_out() {
    let env = Env::new().await;
    let home = root(&env, env.ada).await;
    let node = file(&env, env.ada, home, "one.pdf", "1").await;
    allow(&env, env.ada, false).await;
    let start = since(&env, env.ada, None).await;
    let by_admin = env.cloud.by(env.ada);
    let first = denial(env.ada, "first");
    env.cloud.iam.create_rule(&by_admin, &first).await.unwrap();
    sqlx::raw_sql(A_MINUTE_PASSES)
        .execute(&env.cloud.db)
        .await
        .unwrap();
    let second = denial(env.ada, "second");
    env.cloud.iam.create_rule(&by_admin, &second).await.unwrap();

    heard_at(&env, now()).await;
    let after = since(&env, env.ada, Some(&start.cursor)).await;

    assert_eq!(after.gone, [node]);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_bulk_changes_against_each_other_both_go_through() {
    let env = Env::new().await;
    let one = groups::create(&env.cloud, "one").await.unwrap().id;
    let two = groups::create(&env.cloud, "two").await.unwrap().id;
    let (ada, bob) = (env.ada, env.bob);
    let mut first = env.cloud.db.begin().await.unwrap();
    sqlx::query(JOIN)
        .bind(one)
        .bind(ada)
        .execute(&mut *first)
        .await
        .unwrap();
    let db = env.cloud.db.clone();
    let second = tokio::spawn(async move {
        let mut tx = db.begin().await?;
        for person in [bob, ada] {
            let joined = sqlx::query(JOIN).bind(two).bind(person);
            joined.execute(&mut *tx).await?;
        }
        tx.commit().await
    });
    tokio::time::sleep(Duration::from_millis(500)).await;

    let joined = sqlx::query(JOIN).bind(one).bind(bob);
    let joined = joined.execute(&mut *first).await;
    let committed = match joined {
        Ok(_) => first.commit().await,
        Err(error) => Err(error),
    };
    let other = second.await.unwrap();

    assert!(
        committed.is_ok() && other.is_ok(),
        "{committed:?} {other:?}"
    );
}
