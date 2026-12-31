#![expect(clippy::expect_used)]

use crate::support;
use std::collections::BTreeSet;

use acloud_core::Cloud;
use acloud_core::servers::Line;
use acloud_core::testing::aging;
use laravel::testing::prelude::*;

async fn letter_taken_by(cloud: &Cloud, ann: i64, server: &str) {
    aging::queue_message(&cloud.db, ann, &["bob@example.net"])
        .await
        .expect("queue");
    let mut c = cloud.connection().await.expect("connection");
    let taken = acloud_mail::claim(&mut c, server).await.expect("claim");
    assert!(taken.is_some());
}

async fn is_free(cloud: &Cloud) -> bool {
    let mut c = cloud.connection().await.expect("connection");
    let taken = acloud_mail::claim(&mut c, "server-two").await;
    taken.expect("claim").is_some()
}

async fn joined(cloud: &Cloud) {
    let line = Line {
        version: "0.8.5".to_owned(),
        zone: None,
        store: "s3:all/".to_owned(),
        connections: 1,
        pool: String::new(),
        work: BTreeSet::new(),
    };
    cloud.servers.join(line).await.expect("join");
}

#[laravel::test(app = support::app)]
async fn a_server_that_stops_keeps_the_letter_it_is_sending(app: Application) {
    let cloud = app.resolve::<Cloud>().await;
    let ann = support::member(&app, "ann", false).await.user.id;
    joined(&cloud).await;
    letter_taken_by(&cloud, ann, &cloud.servers.name()).await;

    app::testing::leave_the_others(&cloud).await;

    assert!(!is_free(&cloud).await, "it would arrive twice");
}

#[laravel::test(app = support::app)]
async fn the_letter_of_a_server_that_died_goes_to_another_one(app: Application) {
    let cloud = app.resolve::<Cloud>().await;
    let ann = support::member(&app, "ann", false).await.user.id;
    joined(&cloud).await;
    let own = cloud.servers.name();
    aging::steady_for(&cloud.db, &own, 16)
        .await
        .expect("steady");
    aging::a_server_gone_for(&cloud.db, "server-dead", 41)
        .await
        .expect("dead");
    letter_taken_by(&cloud, ann, "server-dead").await;

    app.tick("take-over").await.expect("the tick runs");

    assert!(is_free(&cloud).await);
}
