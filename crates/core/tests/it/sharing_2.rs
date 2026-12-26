use crate::common::*;
use acloud_base::Error;
use acloud_core::shares::{NewGrantee, PasswordChange, ShareTerms};
use acloud_core::testing::filing::Target;
use acloud_core::testing::history;
use acloud_files::Permissions;
use sqlx::PgPool;

fn target(parent_id: i64, name: &str) -> Target {
    Target {
        parent_id,
        name: name.to_owned(),
        is_overwrite: false,
    }
}

#[sqlx::test]
async fn share_creation_rules_are_enforced(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let cat = user(&w, "cat").await;
    let ar = root_id(&w, ann).await;
    let docs = dir(&w, ann, ar, "docs").await.node.id;
    let new = |grantee, permissions| {
        w.cloud
            .shares
            .create(ann, docs, grantee, terms(permissions))
    };
    assert!(matches!(
        new(NewGrantee::User(ann), Permissions::READ).await,
        Err(Error::Invalid { .. })
    ));
    let past = ShareTerms {
        permissions: Permissions::READ,
        expires_at: Some(1),
        password: PasswordChange::Keep,
    };
    let expired = w
        .cloud
        .shares
        .create(ann, docs, NewGrantee::Link, past)
        .await;
    assert!(matches!(expired, Err(Error::Invalid { .. })));
    let link = new(NewGrantee::Link, Permissions::READ).await.unwrap();
    let acloud_core::shares::Grantee::Link { token, .. } = &link.grantee else {
        panic!("not a link")
    };
    assert_eq!(token.len(), 15);
    let reshare = Permissions::from_bits(1 | 16);
    share_with(&w, ann, docs, bob, reshare).await;
    let above = w
        .cloud
        .shares
        .create(bob, docs, NewGrantee::User(cat), terms(Permissions::EDITOR))
        .await;
    assert!(matches!(above, Err(Error::Forbidden)));
    let inside = w
        .cloud
        .shares
        .create(bob, docs, NewGrantee::User(cat), terms(Permissions::READ))
        .await
        .unwrap();
    assert_eq!(
        w.cloud
            .shares
            .find(cat, inside.id)
            .await
            .err()
            .map(|e| matches!(e, Error::NotFound)),
        Some(true)
    );
    assert!(w.cloud.shares.find(ann, inside.id).await.is_ok());
    assert!(w.cloud.shares.find(bob, inside.id).await.is_ok());
    let viewer_only = w
        .cloud
        .shares
        .create(cat, docs, NewGrantee::User(ann), terms(Permissions::READ))
        .await;
    assert!(matches!(viewer_only, Err(Error::Forbidden)));
    w.cloud
        .shares
        .delete(
            ann,
            w.cloud
                .shares
                .of_node(ann, docs)
                .await
                .unwrap()
                .iter()
                .find(|s| {
                    s.sharer_id == ann && matches!(s.grantee, acloud_core::shares::Grantee::User(_))
                })
                .unwrap()
                .id,
        )
        .await
        .unwrap();
    assert!(w.cloud.shares.find(ann, inside.id).await.is_err());
    assert_eq!(w.cloud.shares.given_by(ann).await.unwrap().len(), 1);
}

#[sqlx::test]
async fn links_are_confined_to_their_subtree_and_respect_expiry_and_sharer(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let ar = root_id(&w, ann).await;
    let shared = dir(&w, ann, ar, "shared").await.node.id;
    let sub = dir(&w, ann, shared, "sub").await.node.id;
    file(&w, ann, sub, "in.txt", "x").await;
    let outside = file(&w, ann, ar, "out.txt", "x").await;
    let sibling = dir(&w, ann, ar, "sibling").await.node.id;
    let link = w
        .cloud
        .shares
        .create(
            ann,
            shared,
            NewGrantee::Link,
            ShareTerms {
                permissions: Permissions::READ,
                expires_at: None,
                password: PasswordChange::Set("link-password-1".into()),
            },
        )
        .await
        .unwrap();
    let acloud_core::shares::Grantee::Link {
        token,
        has_password,
    } = link.grantee
    else {
        panic!("not a link")
    };
    assert!(has_password);
    let cheap = bcrypt::hash("link-password-1", 4).unwrap();
    sqlx::query("UPDATE shares SET password = $1")
        .bind(cheap)
        .execute(&w.db)
        .await
        .unwrap();
    let files = w.cloud.files();
    let shares = &w.cloud.shares;
    assert_eq!(
        shares.link_entry(&token, &[]).await.unwrap().node.id,
        shared
    );
    let entry = shares
        .link_entry(&token, &path(&["sub", "in.txt"]))
        .await
        .unwrap();
    assert_eq!(entry.permissions, Permissions::READ);
    assert_eq!(shares.link_children(&token, shared).await.unwrap().len(), 1);
    assert_eq!(shares.link_children(&token, sub).await.unwrap().len(), 1);
    assert!(matches!(
        shares.link_children(&token, ar).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        shares.link_children(&token, sibling).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        shares.link_children(&token, outside.node.id).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        shares.link_entry(&token, &path(&["..", "out.txt"])).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        shares.link_entry("nope", &[]).await,
        Err(Error::NotFound)
    ));

    assert!(matches!(
        shares.verify_link_password(&token, "wrong", "c").await,
        Err(Error::Unauthorized)
    ));
    shares
        .verify_link_password(&token, "link-password-1", "c")
        .await
        .unwrap();
    for _ in 0..10 {
        let _ = shares
            .verify_link_password(&token, "wrong", "attacker")
            .await;
    }
    assert!(matches!(
        shares
            .verify_link_password(&token, "link-password-1", "attacker")
            .await,
        Err(Error::Throttled)
    ));

    files.trash(ann, sub).await.unwrap();
    assert!(matches!(
        shares.link_entry(&token, &path(&["sub"])).await,
        Err(Error::NotFound)
    ));
    sqlx::query("UPDATE users SET is_disabled = TRUE")
        .execute(&w.db)
        .await
        .unwrap();
    assert!(matches!(
        shares.open_link(&token).await,
        Err(Error::NotFound)
    ));
    sqlx::query("UPDATE users SET is_disabled = FALSE")
        .execute(&w.db)
        .await
        .unwrap();
    assert!(shares.open_link(&token).await.is_ok());
    sqlx::query("UPDATE shares SET expires_at = 1")
        .execute(&w.db)
        .await
        .unwrap();
    assert!(matches!(
        shares.link_entry(&token, &[]).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn copies_get_no_shares_stars_or_versions(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let bob = user(&w, "bob").await;
    let ar = root_id(&w, ann).await;
    let f = file(&w, ann, ar, "f.txt", "one").await;
    file(&w, ann, ar, "f.txt", "two").await;
    w.cloud
        .files()
        .set_starred(ann, f.node.id, true)
        .await
        .unwrap();
    share_with(&w, ann, f.node.id, bob, Permissions::READ).await;
    let copy = w
        .cloud
        .files()
        .copy(ann, f.node.id, target(ar, "g.txt"))
        .await
        .unwrap()
        .entry;
    assert!(!copy.is_starred && !copy.is_shared);
    assert!(
        history::versions(&w.cloud, ann, copy.node.id)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(copy.node.size, 3);
    assert_eq!(size(&w, ann, ar).await, 6);
}
