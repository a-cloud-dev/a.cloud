use acloud_core::Error;
use acloud_core::collections::{Access, NewCollection, Role, home_uri};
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

async fn collection(w: &World, owner: i64, uri: &str) -> Resource {
    let found = w
        .cloud
        .collections
        .access(owner, uri)
        .await
        .expect("collection");
    Resource {
        kind: IamKind::Collection,
        id: found.collection.id,
    }
}

pub async fn book(w: &World, owner: i64) -> Resource {
    collection(w, owner, "contacts").await
}

pub async fn second_book(w: &World, owner: i64) -> Resource {
    let new = NewCollection {
        uri: "second".to_owned(),
        ..NewCollection::default()
    };
    w.cloud
        .collections
        .create(owner, new)
        .await
        .expect("second book");
    collection(w, owner, "second").await
}

pub async fn share(w: &World, owner: i64, with: i64, role: Role) {
    w.cloud
        .collections
        .share_with_user(owner, "contacts", with, role)
        .await
        .expect("share");
}

pub async fn shared(w: &World, user: i64, owner_name: &str) -> Result<Access, Error> {
    let home = home_uri("contacts", owner_name);
    w.cloud.collections.access(user, &home).await
}

pub async fn grants(w: &World, user: i64, owner_name: &str) -> [bool; 3] {
    let found = shared(w, user, owner_name).await;
    found.map_or([false; 3], |access| {
        let grants = access.grants;
        [grants.details, grants.write, grants.manage]
    })
}
