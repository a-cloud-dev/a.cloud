use acloud_base::{Ctx, Error, Result};
use acloud_core::testing::settings::store;
use acloud_files::Permissions;
use acloud_files::shares::{Change, Changes, Grantee, Share, SharedWith, Terms, change, share};
use sqlx::PgPool;

use crate::common::*;

const PASSWORD: &str = "a long enough secret";
const NOTHING: Changes<'static> = Changes {
    permissions: None,
    expires_at: Change::Keep,
    password: Change::Keep,
};

async fn open_link(w: &World, ann: i64) -> Share {
    let root = root_id(w, ann).await;
    let docs = dir(w, ann, root, "docs").await.node.id;
    let terms = Terms {
        permissions: Permissions::READ,
        expires_at: None,
        password: None,
    };
    let mut tx = w.cloud.base.begin();
    let ctx = Ctx::person(ann, &w.cloud.iam);
    let made = share(&mut tx, &ctx, &[docs], &[Grantee::Link], &terms).await;
    tx.commit().await.unwrap();
    made.unwrap().remove(0)
}

async fn changed(w: &World, ann: i64, link: &Share, changes: &Changes<'_>) -> Result<Share> {
    let mut tx = w.cloud.base.begin();
    let ctx = Ctx::person(ann, &w.cloud.iam);
    let mut shares = change(&mut tx, &ctx, &[link.id], changes).await?;
    tx.commit().await?;
    Ok(shares.remove(0))
}

#[sqlx::test]
async fn a_changed_link_keeps_the_password_the_server_asks_for(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let link = open_link(&w, ann).await;
    let token = match &link.with {
        SharedWith::Link { token, .. } => token.clone(),
        other => panic!("not a link: {other:?}"),
    };
    store(&w.cloud.base, "links.password_required", "true")
        .await
        .unwrap();

    assert!(w.cloud.shares.open_link(&token).await.is_ok());
    let without = changed(&w, ann, &link, &NOTHING).await;
    assert!(matches!(without, Err(Error::Invalid { .. })));

    let password = Change::Set(PASSWORD);
    let with = Changes {
        password,
        ..NOTHING
    };
    changed(&w, ann, &link, &with).await.unwrap();
    changed(&w, ann, &link, &NOTHING).await.unwrap();

    let password = Change::Clear;
    let cleared = changed(
        &w,
        ann,
        &link,
        &Changes {
            password,
            ..NOTHING
        },
    )
    .await;
    assert!(matches!(cleared, Err(Error::Invalid { .. })));
}

#[sqlx::test]
async fn a_changed_link_keeps_an_end_when_the_server_asks_for_one(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let link = open_link(&w, ann).await;
    assert_eq!(link.expires_at, None);
    store(&w.cloud.base, "links.expiry_days", "7")
        .await
        .unwrap();

    let expires_at = Change::Clear;
    let cleared = Changes {
        expires_at,
        ..NOTHING
    };
    let link = changed(&w, ann, &link, &cleared).await.unwrap();

    assert!(link.expires_at.is_some());
}

#[sqlx::test]
async fn no_link_is_changed_while_links_are_off(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let link = open_link(&w, ann).await;
    store(&w.cloud.base, "links.enabled", "false")
        .await
        .unwrap();

    let refused = changed(&w, ann, &link, &NOTHING).await;

    assert!(matches!(refused, Err(Error::Forbidden)));
}
