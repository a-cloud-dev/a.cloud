use std::time::Instant;

use acloud_core::Cloud;
use acloud_core::iam::{Condition, Effect, RuleFields};
use acloud_core::testing::holds::hold_servers;
use serde_json::json;

use crate::component_http::live::{PROMISED, editing};

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_against_reading_closes_the_room_of_an_open_file() {
    let editing = editing().await;
    let other = editing.world.database.process().await.into_router();
    let mut page = editing.open(&other).await;
    let member = editing.join(&mut page).await;
    let cloud = editing.world.app.resolve::<Cloud>().await;
    let admin = editing.world.admin.user.id;
    let rule = no_reading();
    cloud
        .iam
        .create_rule(&cloud.by(admin), &rule)
        .await
        .expect("a rule");

    let since = Instant::now();
    assert_eq!(page.message("closed").await["reason"], "revoked");
    assert!(since.elapsed() < PROMISED, "{:?}", since.elapsed());
    let body = json!({ "member": member, "after": 0, "batch": "late", "ops": ["c"] });
    assert_eq!(editing.post("ops", body).await.0, 403);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_closes_the_room_even_before_the_other_server_has_its_new_lease() {
    let editing = editing().await;
    let other = editing.world.database.process().await.into_router();
    let mut page = editing.open(&other).await;
    editing.join(&mut page).await;
    let cloud = editing.world.app.resolve::<Cloud>().await;
    let admin = editing.world.admin.user.id;
    let held = hold_servers(&cloud.db).await.expect("held leases");

    let since = Instant::now();
    let cloud = cloud.clone();
    let adding =
        tokio::spawn(async move { cloud.iam.create_rule(&cloud.by(admin), &no_reading()).await });

    assert_eq!(page.message("closed").await["reason"], "revoked");
    assert!(since.elapsed() < PROMISED, "{:?}", since.elapsed());
    held.rollback().await.expect("released");
    drop(adding.await.expect("the rule was added"));
}

fn no_reading() -> RuleFields {
    RuleFields {
        name: "No reading".to_owned(),
        description: String::new(),
        effect: Effect::Deny,
        actions: vec!["files.node.read".to_owned()],
        principal: None,
        scope: None,
        condition: Condition::Always,
        enabled: true,
    }
}
