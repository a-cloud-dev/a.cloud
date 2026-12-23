use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::iam::{Kind, Resource};
use sqlx::PgPool;

use crate::kit::*;

const ACTION: &str = "files.node.update";
const HEARD_WITHIN: Duration = Duration::from_millis(500);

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
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let ann_root = root_id(&w, ann).await;
    let note = file(&w, ann, ann_root, "n.txt", "x").await.node.id;
    tokio::time::sleep(HEARD_WITHIN).await;
    assert!(may(&other, ann, note).await);

    let rule = crate::rule(&w.cloud, root, &crate::deny("nobody writes", &[ACTION])).await;
    tokio::time::sleep(HEARD_WITHIN).await;
    assert!(!may(&other, ann, note).await);

    let deleted = w.cloud.iam.delete_rule(root, rule.id).await;
    deleted.expect("delete");
    tokio::time::sleep(HEARD_WITHIN).await;
    assert!(may(&other, ann, note).await);
}
