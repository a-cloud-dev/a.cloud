use std::time::{Duration, Instant};

use acloud_apps::{Change, ComponentGrant, DEFAULT_COMPONENT_SCOPE};
use acloud_base::rights::WITHDRAWN_WITHIN;
use acloud_core::Cloud;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_engine::Engine;
use laravel::testing::prelude::*;

use super::{Counted, PLUGIN};

const A_WHILE: Duration = Duration::from_millis(300);

async fn until_it_runs(counted: &Counted) {
    let engine = counted.world.app.resolve::<Engine>().await;
    while engine.status().await.expect("a status").stats.running_calls == 0 {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(A_WHILE).await;
}

async fn withdraw(counted: &Counted) {
    let cloud = counted.world.app.resolve::<Cloud>().await;
    let grant = ComponentGrant {
        plugin: PLUGIN,
        capability: "acloud:platform/authorization",
        resource: None,
    };
    let revoked = committed(&cloud, async |tx| {
        let change = Change::Revoke(grant);
        acloud_apps::permit(tx, DEFAULT_COMPONENT_SCOPE, change, &By::System("test")).await
    });
    revoked.await.expect("withdrawn");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_right_withdrawn_in_the_middle_of_a_page_ends_at_its_next_host_call() {
    let counted = Counted::with_the_app().await;
    let path = format!("/apps/{PLUGIN}/until-refused?call");
    let asked = counted
        .world
        .app
        .get(&path)
        .acting_as(&counted.world.member)
        .header("x-acloud-zone", "admin")
        .header("x-plugin-call", "1");

    let page = async { (asked.await.text(), Instant::now()) };
    let withdrawal = async {
        until_it_runs(&counted).await;
        withdraw(&counted).await;
        Instant::now()
    };
    let ((answer, answered), withdrawn) = tokio::join!(page, withdrawal);

    assert!(answer.contains("refused"), "{answer}");
    let taken = answered.saturating_duration_since(withdrawn);
    assert!(taken < WITHDRAWN_WITHIN, "{taken:?}");
}
