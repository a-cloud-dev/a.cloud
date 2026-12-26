use acloud_base::{Error, Result};
use acloud_core::files::Permissions;
use acloud_core::shares::{Grantee, NewGrantee, PasswordChange, Share, ShareTerms};
use acloud_core::testing::settings::store;
use sqlx::PgPool;

use crate::common::*;

const PASSWORD: &str = "a long enough secret";

async fn link(w: &World, ann: i64) -> Share {
    let root = root_id(w, ann).await;
    let docs = dir(w, ann, root, "docs").await.node.id;
    w.cloud
        .shares
        .create(ann, docs, NewGrantee::Link, terms(Permissions::VIEWER))
        .await
        .unwrap()
}

async fn changed(w: &World, ann: i64, link: &Share, password: PasswordChange) -> Result<Share> {
    let terms = ShareTerms {
        password,
        ..terms(Permissions::VIEWER)
    };
    w.cloud.shares.update(ann, link.id, terms).await
}

fn has_password(share: &Share) -> bool {
    matches!(
        share.grantee,
        Grantee::Link {
            has_password: true,
            ..
        }
    )
}

#[sqlx::test]
async fn a_changed_link_keeps_the_password_the_server_asks_for(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let link = link(&w, ann).await;
    let Grantee::Link { token, .. } = &link.grantee else {
        panic!("not a link");
    };
    store(&w.cloud.base, "links.password_required", "true")
        .await
        .unwrap();

    assert!(w.cloud.shares.open_link(token).await.is_ok());
    let without = changed(&w, ann, &link, PasswordChange::Keep).await;
    assert!(matches!(without, Err(Error::Invalid { .. })));

    let set = PasswordChange::Set(PASSWORD.to_owned());
    assert!(has_password(&changed(&w, ann, &link, set).await.unwrap()));
    let kept = changed(&w, ann, &link, PasswordChange::Keep).await.unwrap();
    assert!(has_password(&kept));
    for gone in [PasswordChange::Clear, PasswordChange::Set(String::new())] {
        let refused = changed(&w, ann, &link, gone).await;
        assert!(matches!(refused, Err(Error::Invalid { .. })));
    }
    assert!(has_password(
        &w.cloud.shares.find(ann, link.id).await.unwrap()
    ));
}

#[sqlx::test]
async fn a_changed_link_keeps_an_end_when_the_server_asks_for_one(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let link = link(&w, ann).await;
    assert_eq!(link.expires_at, None);
    store(&w.cloud.base, "links.expiry_days", "7")
        .await
        .unwrap();

    let link = changed(&w, ann, &link, PasswordChange::Keep).await.unwrap();

    assert!(link.expires_at.is_some());
}

#[sqlx::test]
async fn no_link_is_changed_while_links_are_off(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let link = link(&w, ann).await;
    let person = share_with(&w, ann, link.node_id, bob, Permissions::VIEWER).await;
    store(&w.cloud.base, "links.enabled", "false")
        .await
        .unwrap();

    let refused = changed(&w, ann, &link, PasswordChange::Keep).await;

    assert!(matches!(refused, Err(Error::Forbidden)));
    let editor = terms(Permissions::EDITOR);
    let raised = w.cloud.shares.update(ann, person.id, editor).await.unwrap();
    assert_eq!(raised.permissions, Permissions::EDITOR);
    assert_eq!(raised.expires_at, None);
}
