use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::instance::{InstanceChange, InstanceSettings};
use sqlx::PgPool;

use crate::common::{user, world};

fn without_links(found: InstanceSettings) -> InstanceChange {
    InstanceChange {
        name: found.name,
        language: found.language,
        start_page: found.start_page,
        links_enabled: false,
        link_expiry_days: found.link_expiry_days,
        link_password_required: true,
        nextcloud_clients: found.nextcloud_clients,
        own_position: found.own_position,
    }
}

#[sqlx::test]
async fn links_switched_off_on_one_server_are_shown_as_off_on_the_other(db: PgPool) {
    let w = world(db.clone());
    let data = tempfile::tempdir().unwrap();
    let other = Cloud::with_pool(db.clone(), data.path()).unwrap();
    let root = admin(&w, &db).await;
    let before = other.instance.read().await.unwrap();
    assert!(before.links_enabled && !before.link_password_required);

    w.cloud
        .instance
        .update(&w.cloud.by(root), &without_links(before))
        .await
        .unwrap();

    let after = other.instance.read().await.unwrap();
    assert!(!after.links_enabled && after.link_password_required);
}

async fn admin(w: &crate::common::World, db: &PgPool) -> i64 {
    let root = user(w, "root").await;
    sqlx::query("UPDATE users SET is_admin = true WHERE id = $1")
        .bind(root)
        .execute(db)
        .await
        .unwrap();
    root
}

async fn until(what: impl AsyncFn() -> bool) {
    let waiting = async {
        while !what().await {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), waiting)
        .await
        .unwrap();
}

#[sqlx::test]
async fn nextcloud_clients_switched_off_on_one_server_are_off_on_the_other(db: PgPool) {
    let w = world(db.clone());
    let data = tempfile::tempdir().unwrap();
    let other = Cloud::with_pool(db.clone(), data.path()).unwrap();
    let rights = other.rights();
    until(async || rights.leased_revision().is_some()).await;
    let root = admin(&w, &db).await;
    assert!(other.instance.nextcloud_clients().await.unwrap());
    let change = InstanceChange {
        nextcloud_clients: false,
        ..without_links(other.instance.read().await.unwrap())
    };

    w.cloud
        .instance
        .update(&w.cloud.by(root), &change)
        .await
        .unwrap();

    assert!(!w.cloud.instance.nextcloud_clients().await.unwrap());
    until(async || !other.instance.nextcloud_clients().await.unwrap()).await;
}
