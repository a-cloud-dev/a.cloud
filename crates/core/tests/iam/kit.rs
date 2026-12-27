use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::iam::{Kind as IamKind, Resource};
use acloud_files::Permissions;
use acloud_rights::Rights;

pub use crate::common::*;

pub async fn site_admin(w: &World, username: &str) -> i64 {
    let id = user(w, username).await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(id)
        .execute(&w.db)
        .await
        .expect("admin");
    id
}

pub async fn group(w: &World, name: &str, members: &[i64]) -> i64 {
    let group = acloud_core::testing::groups::create(&w.cloud, name)
        .await
        .expect("group");
    acloud_core::testing::groups::set_members(&w.cloud, group.id, members)
        .await
        .expect("members");
    group.id
}

pub async fn note(w: &World, owner: i64) -> Resource {
    let root = root_id(w, owner).await;
    Resource {
        kind: IamKind::Node,
        id: file(w, owner, root, "note.txt", "x").await.node.id,
    }
}

pub async fn share(w: &World, owner: i64, note: Resource, with: i64, rights: Permissions) {
    share_with(w, owner, note.id, with, rights).await;
}

pub async fn rights(w: &World, user: i64, note: Resource) -> [bool; 3] {
    let found = w.cloud.files().find(user, note.id).await;
    found.map_or([false; 3], |entry| {
        [Permissions::READ, Permissions::UPDATE, Permissions::SHARE]
            .map(|right| entry.permissions.allows(right))
    })
}

pub async fn proven(cloud: &Cloud) -> Rights {
    let rights = cloud.rights();
    let patience = Duration::from_secs(20);
    let leased = async {
        let newest: i64 = sqlx::query_scalar("SELECT revision FROM plugin_rights_revision")
            .fetch_one(&cloud.db)
            .await
            .expect("the revision");
        while rights.leased_revision() < Some(newest) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(patience, leased)
        .await
        .expect("a proof");
    rights
}
