use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::iam::{Kind, Resource};
use acloud_core::testing::rights::mute_notifications;
use sqlx::PgPool;

use crate::kit::*;

const ACTION: &str = "files.node.update";
const HEARD_WITHIN: Duration = Duration::from_millis(500);
const PROMISED: Duration = Duration::from_secs(4);
const CUT: &str = "SELECT count(*) FILTER (WHERE pg_terminate_backend(pid)) FROM pg_stat_activity
    WHERE datname = current_database() AND query ILIKE 'LISTEN%acloud_plugin_rights%'";
const DENY: &str = "INSERT INTO iam_rules (name, effect, actions, created_at, updated_at)
    VALUES ('unheard', 'deny', ARRAY[$1], 0, 0)";

async fn may(cloud: &Cloud, user: i64, node: i64) -> bool {
    let resource = Resource {
        kind: Kind::Node,
        id: node,
    };
    let decision = cloud.iam.decide(user, ACTION, resource).await;
    decision.expect("decision").allowed
}

#[sqlx::test]
async fn a_rule_changed_on_one_node_counts_on_the_other_at_once(db: PgPool) {
    let w = world(db.clone());
    let data = tempfile::tempdir().expect("tempdir");
    let other = Cloud::with_pool(db, data.path()).expect("second node");
    let _kept = [proven(&w.cloud).await, proven(&other).await];
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let ann_root = root_id(&w, ann).await;
    let note = file(&w, ann, ann_root, "n.txt", "x").await.node.id;
    tokio::time::sleep(HEARD_WITHIN).await;
    assert!(may(&other, ann, note).await);

    let rule = crate::rule(&w.cloud, root, &crate::deny("nobody writes", &[ACTION])).await;
    tokio::time::sleep(HEARD_WITHIN).await;
    assert!(!may(&other, ann, note).await);

    let deleted = w.cloud.iam.delete_rule(&w.cloud.by(root), rule.id).await;
    deleted.expect("delete");
    tokio::time::sleep(HEARD_WITHIN).await;
    assert!(may(&other, ann, note).await);
}

#[sqlx::test]
async fn a_node_that_lost_its_notices_forgets_the_rules_it_kept(db: PgPool) {
    let w = world(db.clone());
    let data = tempfile::tempdir().expect("tempdir");
    let other = Cloud::with_pool(db.clone(), data.path()).expect("second node");
    let _kept = [proven(&w.cloud).await, proven(&other).await];
    let ann = user(&w, "ann").await;
    let ann_root = root_id(&w, ann).await;
    let note = file(&w, ann, ann_root, "n.txt", "x").await.node.id;
    tokio::time::sleep(HEARD_WITHIN).await;
    assert!(may(&other, ann, note).await);

    let mut unheard = db.begin().await.expect("begin");
    let cut: i64 = sqlx::query_scalar(CUT)
        .fetch_one(&mut *unheard)
        .await
        .expect("cut");
    sqlx::query(DENY)
        .bind(ACTION)
        .execute(&mut *unheard)
        .await
        .expect("deny");
    unheard.commit().await.expect("commit");
    tokio::time::sleep(HEARD_WITHIN).await;

    assert!(cut >= 2);
    assert!(!may(&other, ann, note).await);
}

#[sqlx::test]
async fn a_node_that_hears_nothing_knows_a_new_rule_in_time(db: PgPool) {
    let w = world(db.clone());
    let data = tempfile::tempdir().expect("tempdir");
    let other = Cloud::with_pool(db.clone(), data.path()).expect("second node");
    let _kept = proven(&other).await;
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let ann_root = root_id(&w, ann).await;
    let note = file(&w, ann, ann_root, "n.txt", "x").await.node.id;
    mute_notifications(&db).await.expect("silence");
    assert!(may(&other, ann, note).await);

    crate::rule(&w.cloud, root, &crate::deny("nobody writes", &[ACTION])).await;

    let denied = async {
        while may(&other, ann, note).await {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let in_time = tokio::time::timeout(PROMISED, denied).await;
    assert!(in_time.is_ok());
}
