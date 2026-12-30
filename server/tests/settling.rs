use std::time::{Duration, Instant};

use crate::support;
use acloud_core::Cloud;
use acloud_core::testing::holds::hold_servers;
use laravel::testing::prelude::*;
use serde_json::json;
use tokio::time::timeout;

const PROMISED: Duration = Duration::from_secs(4);
const PATIENCE: Duration = Duration::from_secs(20);
const AT_ONCE: Duration = Duration::from_secs(3);

#[laravel::test(app = support::app)]
async fn a_stored_change_of_rights_is_a_success_without_the_other_servers(app: Application) {
    let admin = support::member(&app, "root", true).await;
    let cloud = app.resolve::<Cloud>().await;
    let rule = json!({
        "name": "External sharing off", "description": "", "effect": "deny",
        "actions": ["files.share.link"], "principal": null, "scope": null,
        "condition": "always", "conditionRole": null, "enabled": true
    });
    let _silent = hold_servers(&cloud.db).await.expect("a lock");
    let started = Instant::now();

    let request = app
        .post("/admin/iam/rules")
        .acting_as(&admin)
        .with_session(crate::support::confirmed())
        .from("/admin/permissions")
        .header("accept", support::VISIT)
        .json(rule);
    let answer = timeout(PATIENCE, request).await.expect("an answer");

    answer.assert_redirect_back_without_errors();
    assert!(started.elapsed() >= PROMISED, "{:?}", started.elapsed());
    let rules = cloud
        .iam
        .list_rules(&cloud.by(admin.user.id))
        .await
        .expect("rules");
    assert!(rules.iter().any(|rule| rule.name == "External sharing off"));
}

#[laravel::test(app = support::app)]
async fn a_change_that_touches_no_right_waits_for_no_server(app: Application) {
    let mia = support::member(&app, "mia", false).await;
    let cloud = app.resolve::<Cloud>().await;
    let home = cloud
        .files()
        .root(mia.user.id)
        .await
        .expect("a home")
        .node
        .id;
    let _silent = hold_servers(&cloud.db).await.expect("a lock");
    let started = Instant::now();

    let request = app
        .put(format!("/files?parentId={home}&name=letter.txt"))
        .acting_as(&mia)
        .with_session(crate::support::confirmed())
        .header("content-type", "application/octet-stream")
        .header("accept", "application/json")
        .body("hello");
    let answer = timeout(PATIENCE, request).await.expect("an answer");

    assert!(answer.status().as_u16() < 400, "{}", answer.status());
    assert!(started.elapsed() < AT_ONCE, "{:?}", started.elapsed());
}
