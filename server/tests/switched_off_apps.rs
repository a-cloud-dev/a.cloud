#![expect(dead_code, clippy::expect_used)]

mod support;

use std::collections::BTreeMap;

use acloud_core::Cloud;
use acloud_core::notifications::NewNotification;
use laravel::testing::prelude::*;

async fn switch_off(cloud: &Cloud, apps: &str) {
    cloud
        .settings
        .set("instance.apps_off", apps)
        .await
        .expect("setting");
}

async fn feed_apps(cloud: &Cloud, user_id: i64) -> Vec<String> {
    let feed = app::support::notification_feed::feed(cloud, user_id)
        .await
        .expect("feed");
    let mut apps: Vec<String> = feed.items.into_iter().map(|item| item.app).collect();
    apps.sort();
    assert_eq!(usize::try_from(feed.unread).ok(), Some(apps.len()));
    apps
}

#[laravel::test(app = support::app)]
async fn the_feed_drops_notifications_of_switched_off_apps(app: Application) {
    let alice = support::member(&app, "alice", false).await;
    let cloud = app.resolve::<Cloud>().await;
    for name in ["files", "wiki", "projects"] {
        let notification = NewNotification {
            app: name,
            kind: "mention",
            title: "Hello",
            details: BTreeMap::new(),
            href: None,
        };
        cloud
            .notifications
            .push(alice.user.id, notification)
            .await
            .expect("push");
    }
    assert_eq!(
        feed_apps(&cloud, alice.user.id).await,
        ["files", "projects", "wiki"]
    );
    switch_off(&cloud, "wiki,projects").await;
    assert_eq!(feed_apps(&cloud, alice.user.id).await, ["files"]);
}
