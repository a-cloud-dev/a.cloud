use acloud_core::Error;
use acloud_core::collections::{Access, Kind, Role, home_uri};
use acloud_core::iam::{Kind as IamKind, Resource};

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
    let group = w.cloud.groups.create(name).await.expect("group");
    w.cloud
        .groups
        .set_members(group.id, members)
        .await
        .expect("members");
    group.id
}

pub async fn collection(w: &World, owner: i64, kind: Kind, uri: &str) -> Resource {
    let found = w
        .cloud
        .collections
        .access(owner, kind, uri)
        .await
        .expect("collection");
    Resource {
        kind: IamKind::Collection,
        id: found.collection.id,
    }
}

pub async fn calendar(w: &World, owner: i64) -> Resource {
    collection(w, owner, Kind::Calendar, "personal").await
}

pub async fn share(w: &World, owner: i64, with: i64, role: Role) {
    w.cloud
        .collections
        .share_with_user(owner, Kind::Calendar, "personal", with, role)
        .await
        .expect("share");
}

pub async fn shared(w: &World, user: i64, owner_name: &str) -> Result<Access, Error> {
    let home = home_uri("personal", owner_name);
    w.cloud
        .collections
        .access(user, Kind::Calendar, &home)
        .await
}

pub async fn grants(w: &World, user: i64, owner_name: &str) -> [bool; 3] {
    let found = shared(w, user, owner_name).await;
    found.map_or([false; 3], |access| {
        let grants = access.grants;
        [grants.details, grants.write, grants.manage]
    })
}
