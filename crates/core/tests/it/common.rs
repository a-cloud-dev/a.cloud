use acloud_files::shares::{Grantee, Share, Terms};
use std::time::Duration;

use acloud_base::{Db, Error};
use acloud_core::Cloud;
use acloud_core::iam::Iam;
use acloud_core::testing::filing::{Condition, Put};
use acloud_core::testing::gate_over;
use acloud_files::{Entry, Permissions, Written};
use bytes::Bytes;
use sqlx::PgPool;
use tempfile::TempDir;

pub struct World {
    pub cloud: Cloud,
    pub db: PgPool,
    pub _dir: TempDir,
}

pub fn world(db: PgPool) -> World {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut cloud = Cloud::with_pool(db.clone(), dir.path()).expect("cloud");
    cloud.home = cloud.home.with_patience(Duration::from_secs(20));
    World {
        cloud,
        db,
        _dir: dir,
    }
}

pub async fn one_connection(db: &PgPool) -> PgPool {
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(3))
        .connect_with((*db.connect_options()).clone())
        .await
        .expect("one connection")
}

pub async fn user(world: &World, username: &str) -> i64 {
    let hash = bcrypt::hash("correct horse battery", 4).expect("hash");
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO users (username, display_name, password, created_at) VALUES ($1, $1, $2, 0) RETURNING id",
    )
    .bind(username)
    .bind(hash)
    .fetch_one(&world.db)
    .await
    .expect("user");
    sqlx::query(
        "INSERT INTO nodes (owner_id, name, is_dir, mime, etag, mtime, created_at) \
         VALUES ($1, '', TRUE, 'httpd/unix-directory', fresh_etag(), 0, 0)",
    )
    .bind(id)
    .execute(&world.db)
    .await
    .expect("root");
    id
}

pub async fn root_id(world: &World, user: i64) -> i64 {
    world.cloud.files().root(user).await.expect("root").node.id
}

pub async fn dir(world: &World, user: i64, parent: i64, name: &str) -> Entry {
    world
        .cloud
        .files()
        .create_dir(user, parent, name)
        .await
        .expect("dir")
}

pub async fn try_file(
    world: &World,
    user: i64,
    parent: i64,
    name: &str,
    body: &str,
) -> Result<Written, Error> {
    let stream =
        futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from(body.to_owned()))]);
    let blob = world.cloud.blobs.store(stream, None, ()).await?.0;
    world
        .cloud
        .files()
        .put(
            user,
            Put {
                parent_id: parent,
                name: name.to_owned(),
                blob,
                mtime: None,
                condition: Condition::None,
                checksum: None,
            },
        )
        .await
}

pub async fn file(world: &World, user: i64, parent: i64, name: &str, body: &str) -> Entry {
    try_file(world, user, parent, name, body)
        .await
        .expect("file")
        .entry
}

pub fn terms(permissions: Permissions) -> Terms<'static> {
    Terms {
        permissions,
        expires_at: None,
        password: None,
    }
}

pub async fn share_with(
    world: &World,
    from: i64,
    node: i64,
    to: i64,
    permissions: Permissions,
) -> Share {
    world
        .cloud
        .shares()
        .create(from, node, Grantee::Person(to), terms(permissions))
        .await
        .expect("share")
}

pub async fn etag(world: &World, user: i64, node: i64) -> String {
    world
        .cloud
        .files()
        .find(user, node)
        .await
        .expect("find")
        .node
        .etag
}

pub async fn size(world: &World, user: i64, node: i64) -> i64 {
    world
        .cloud
        .files()
        .find(user, node)
        .await
        .expect("find")
        .node
        .size
}

pub fn path(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

pub async fn one_connection_and_gate(pool: &PgPool) -> (Db, Iam) {
    let single = one_connection(pool).await;
    let gate = gate_over(&single);
    (Db::new(single), gate)
}

pub async fn until(what: impl AsyncFn() -> bool) {
    let waiting = async {
        while !what().await {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), waiting)
        .await
        .expect("in time");
}
