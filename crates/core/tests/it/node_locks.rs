use std::time::Duration;

use crate::common::*;
use acloud_base::{Actor, Ctx, Db, Error, Keys};
use acloud_core::files::Permissions;
use acloud_files::locks::{self, MAX_TIMEOUT, NewLock, Spot};
use acloud_files::properties::{self, Change, Property};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

async fn one_connection(pool: &PgPool) -> Db {
    let options = pool.connect_options().as_ref().clone();
    let single = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(2))
        .connect_with(options)
        .await
        .unwrap();
    Db::new(single)
}

const fn exclusive(node_id: i64) -> NewLock<'static> {
    NewLock {
        node_id,
        is_exclusive: true,
        is_infinite: false,
        owner_info: "",
        timeout: MAX_TIMEOUT,
    }
}

fn named(name: &str) -> Change {
    Change::Set(Property {
        namespace: "urn:x".to_owned(),
        name: name.to_owned(),
        value: "1".to_owned(),
    })
}

#[sqlx::test]
async fn a_lock_and_a_property_are_written_over_one_connection(pool: PgPool) {
    let w = world(pool.clone());
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let node = file(&w, ann, root, "a.txt", "x").await.node.id;
    let db = one_connection(&pool).await;
    let ctx = Ctx::person(ann, &w.cloud.iam);

    let mut tx = db.begin();
    let held = locks::lock(&mut tx, &ctx, &exclusive(node)).await.unwrap();
    let keys = [held.token.clone()];
    let holder = Ctx {
        keys: Keys::Tokens(&keys),
        ..ctx
    };
    locks::require_free(tx.conn().await.unwrap(), &holder, &[Spot::Node(node)])
        .await
        .unwrap();
    properties::change(&mut tx, &holder, node, &[named("a")])
        .await
        .unwrap();
    let renewed = locks::refresh(&mut tx, &holder, node, 60).await.unwrap();
    assert_eq!(renewed.unwrap().timeout, 60);
    assert!(
        locks::unlock(&mut tx, &holder, node, Some(&held.token))
            .await
            .unwrap()
    );
    assert_eq!(locks::sweep(&mut tx).await.unwrap(), 0);
    tx.commit().await.unwrap();

    let mut c = db.connection().await.unwrap();
    assert!(locks::list(&mut c, &[node]).await.unwrap().is_empty());
    let kept = properties::list(&mut c, &ctx, &[node]).await.unwrap();
    assert_eq!(kept[&node].len(), 1);
}

#[sqlx::test]
async fn nothing_stays_of_a_transaction_that_is_dropped(pool: PgPool) {
    let w = world(pool);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let ctx = Ctx::person(ann, &w.cloud.iam);
    let mut tx = w.cloud.base.begin();
    locks::lock(&mut tx, &ctx, &exclusive(root)).await.unwrap();
    drop(tx);
    let mut c = w.cloud.base.connection().await.expect("connection");
    assert!(locks::list(&mut c, &[root]).await.unwrap().is_empty());
}

#[sqlx::test]
async fn only_the_owner_of_a_file_locks_it_for_longer_than_an_hour(pool: PgPool) {
    let w = world(pool);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let carl = user(&w, "carl").await;
    let root = root_id(&w, ann).await;
    let docs = dir(&w, ann, root, "docs").await.node.id;
    share_with(&w, ann, docs, bob, Permissions::EDITOR).await;
    let shared = |node_id| NewLock {
        is_exclusive: false,
        ..exclusive(node_id)
    };

    for (person, longest) in [(ann, MAX_TIMEOUT), (bob, 3_600)] {
        let ctx = Ctx::person(person, &w.cloud.iam);
        let mut tx = w.cloud.base.begin();
        let held = locks::lock(&mut tx, &ctx, &shared(docs)).await.unwrap();
        assert_eq!(held.timeout, longest);
        let keys = [held.token];
        let holder = Ctx {
            keys: Keys::Tokens(&keys),
            ..ctx
        };
        let renewed = locks::refresh(&mut tx, &holder, docs, i64::MAX).await;
        assert_eq!(renewed.unwrap().unwrap().timeout, longest);
        tx.commit().await.unwrap();
    }

    let mut tx = w.cloud.base.begin();
    let stranger = Ctx::person(carl, &w.cloud.iam);
    assert!(matches!(
        locks::lock(&mut tx, &stranger, &shared(docs)).await,
        Err(Error::NotFound)
    ));
    let link = Ctx {
        actor: Actor::Link(1),
        ..stranger
    };
    assert!(matches!(
        locks::lock(&mut tx, &link, &shared(docs)).await,
        Err(Error::Forbidden)
    ));
}

#[sqlx::test]
async fn tokens_apply_in_the_order_they_were_asked(pool: PgPool) {
    let w = world(pool);
    let ann = user(&w, "ann").await;
    let root = root_id(&w, ann).await;
    let docs = dir(&w, ann, root, "docs").await.node.id;
    let inside = file(&w, ann, docs, "a.txt", "x").await.node.id;
    let ctx = Ctx::person(ann, &w.cloud.iam);
    let mut tx = w.cloud.base.begin();
    let held = locks::lock(&mut tx, &ctx, &exclusive(docs)).await.unwrap();
    let asked = [
        (Spot::Node(inside), held.token.clone()),
        (Spot::Node(docs), held.token.clone()),
        (Spot::NewIn(docs), held.token.clone()),
        (Spot::Node(docs), "other".to_owned()),
    ];
    let live = locks::applying(tx.conn().await.unwrap(), &asked)
        .await
        .unwrap();
    assert_eq!(live, [false, true, false, false]);
}
