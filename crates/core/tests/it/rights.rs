use acloud_base::Error;
use acloud_core::testing::filing::Target;
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, SharedWith};
use sqlx::PgPool;

use crate::common::*;

fn target(parent_id: i64, name: &str) -> Target {
    Target {
        parent_id,
        name: name.to_owned(),
        is_overwrite: false,
    }
}

async fn token_of(w: &World, user: i64, node: i64) -> String {
    let link = w
        .cloud
        .shares()
        .create(user, node, Grantee::Link, terms(Permissions::READ))
        .await
        .unwrap();
    match link.with {
        SharedWith::Link { token, .. } => token,
        _ => unreachable!(),
    }
}

#[sqlx::test]
async fn a_reshare_dies_when_the_sharers_own_share_expires(db: PgPool) {
    let w = world(db);
    let (a, b, c) = (
        user(&w, "a").await,
        user(&w, "b").await,
        user(&w, "c").await,
    );
    let root = root_id(&w, a).await;
    let f = dir(&w, a, root, "f").await.node.id;
    let x = file(&w, a, f, "x.txt", "secret").await.node.id;
    share_with(&w, a, f, b, Permissions::ALL).await;
    share_with(&w, b, f, c, Permissions::READ).await;
    assert!(w.cloud.files().find(c, x).await.is_ok());
    sqlx::query("UPDATE shares SET expires_at = 1 WHERE sharer_id = $1")
        .bind(a)
        .execute(&w.db)
        .await
        .unwrap();
    assert!(matches!(
        w.cloud.files().find(b, x).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        w.cloud.files().find(c, x).await,
        Err(Error::NotFound)
    ));
    assert!(w.cloud.files().shared_with(c).await.unwrap().is_empty());
    assert!(
        w.cloud
            .files()
            .search(c, "x.txt", 10)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
async fn a_reshare_is_masked_by_the_sharers_current_rights(db: PgPool) {
    let w = world(db);
    let (a, b, c) = (
        user(&w, "a").await,
        user(&w, "b").await,
        user(&w, "c").await,
    );
    let root = root_id(&w, a).await;
    let f = dir(&w, a, root, "f").await.node.id;
    let share = share_with(&w, a, f, b, Permissions::ALL).await;
    share_with(&w, b, f, c, Permissions::EDITOR).await;
    assert!(w.cloud.files().create_dir(c, f, "ok").await.is_ok());
    w.cloud
        .shares()
        .update(a, share.id, terms(Permissions::from_bits(17)))
        .await
        .unwrap();
    assert_eq!(
        w.cloud.files().find(c, f).await.unwrap().permissions,
        Permissions::READ
    );
    assert!(w.cloud.files().create_dir(c, f, "evil").await.is_err());
    sqlx::query("UPDATE shares SET permissions = 1 WHERE id = $1")
        .bind(share.id)
        .execute(&w.db)
        .await
        .unwrap();
    assert!(matches!(
        w.cloud.files().find(c, f).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn reshares_and_links_die_with_group_membership(db: PgPool) {
    let w = world(db);
    let (a, b, c) = (
        user(&w, "a").await,
        user(&w, "b").await,
        user(&w, "c").await,
    );
    let root = root_id(&w, a).await;
    let f = dir(&w, a, root, "f").await.node.id;
    let group = acloud_core::testing::groups::create(&w.cloud, "g")
        .await
        .unwrap();
    acloud_core::testing::groups::set_members(&w.cloud, group.id, &[b])
        .await
        .unwrap();
    w.cloud
        .shares()
        .create(a, f, Grantee::Group(group.id), terms(Permissions::ALL))
        .await
        .unwrap();
    share_with(&w, b, f, c, Permissions::READ).await;
    let token = token_of(&w, b, f).await;
    assert!(w.cloud.shares().open_link(&token).await.is_ok());
    assert!(w.cloud.files().find(c, f).await.is_ok());

    acloud_core::testing::groups::set_members(&w.cloud, group.id, &[])
        .await
        .unwrap();
    assert!(w.cloud.files().find(b, f).await.is_err());
    assert!(w.cloud.files().find(c, f).await.is_err());
    assert!(matches!(
        w.cloud.shares().open_link(&token).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        w.cloud.shares().link_entry(&token, &[]).await,
        Err(Error::NotFound)
    ));

    acloud_core::testing::groups::set_members(&w.cloud, group.id, &[b])
        .await
        .unwrap();
    assert!(w.cloud.shares().open_link(&token).await.is_ok());
    acloud_core::testing::groups::delete(&w.cloud, group.id)
        .await
        .unwrap();
    assert!(matches!(
        w.cloud.shares().open_link(&token).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn a_reshare_dies_when_the_node_leaves_the_sharers_reach(db: PgPool) {
    let w = world(db);
    let (a, b, c) = (
        user(&w, "a").await,
        user(&w, "b").await,
        user(&w, "c").await,
    );
    let root = root_id(&w, a).await;
    let f = dir(&w, a, root, "f").await.node.id;
    let private = dir(&w, a, root, "private").await.node.id;
    let x = file(&w, a, f, "x.txt", "secret").await.node.id;
    share_with(&w, a, f, b, Permissions::ALL).await;
    share_with(&w, b, x, c, Permissions::READ).await;
    assert!(w.cloud.files().find(c, x).await.is_ok());
    w.cloud
        .files()
        .relocate(a, x, target(private, "x.txt"))
        .await
        .unwrap();
    assert!(w.cloud.files().find(b, x).await.is_err());
    assert!(w.cloud.files().find(c, x).await.is_err());
}

#[sqlx::test]
async fn the_sharers_missing_share_right_disables_their_grants(db: PgPool) {
    let w = world(db);
    let (a, b, c) = (
        user(&w, "a").await,
        user(&w, "b").await,
        user(&w, "c").await,
    );
    let root = root_id(&w, a).await;
    let f = dir(&w, a, root, "f").await.node.id;
    let share = share_with(&w, a, f, b, Permissions::ALL).await;
    share_with(&w, b, f, c, Permissions::READ).await;
    sqlx::query("UPDATE shares SET permissions = 15 WHERE id = $1")
        .bind(share.id)
        .execute(&w.db)
        .await
        .unwrap();
    assert!(w.cloud.files().find(b, f).await.is_ok());
    assert!(matches!(
        w.cloud.files().find(c, f).await,
        Err(Error::NotFound)
    ));
}
