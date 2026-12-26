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
    }
}

#[sqlx::test]
async fn links_switched_off_on_one_server_are_shown_as_off_on_the_other(db: PgPool) {
    let w = world(db.clone());
    let data = tempfile::tempdir().unwrap();
    let other = Cloud::with_pool(db.clone(), data.path()).unwrap();
    let root = user(&w, "root").await;
    sqlx::query("UPDATE users SET is_admin = true WHERE id = $1")
        .bind(root)
        .execute(&db)
        .await
        .unwrap();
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
