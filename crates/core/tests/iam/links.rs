use acloud_base::Error;
use acloud_core::iam::{Principal, Resource};
use acloud_files::Permissions;
use acloud_files::shares::Grantee;
use sqlx::PgPool;

use crate::common::*;

async fn link(w: &World, user: i64, node: i64) -> Result<(), Error> {
    w.cloud
        .shares()
        .create(user, node, Grantee::Link, terms(Permissions::READ))
        .await
        .map(|_| ())
}

#[sqlx::test]
async fn external_sharing_off_and_guests_may_not_share_outside(db: PgPool) {
    let w = world(db);
    let root = user(&w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(root)
        .execute(&w.db)
        .await
        .expect("admin");
    let ann = user(&w, "ann").await;
    let guest = user(&w, "guest").await;
    let guests = acloud_core::testing::groups::create(&w.cloud, "guests")
        .await
        .expect("group");
    acloud_core::testing::groups::set_members(&w.cloud, guests.id, &[guest])
        .await
        .expect("members");
    let (ann_root, guest_root) = (root_id(&w, ann).await, root_id(&w, guest).await);
    let ann_dir = dir(&w, ann, ann_root, "d").await.node.id;
    let guest_dir = dir(&w, guest, guest_root, "d").await.node.id;
    link(&w, ann, ann_dir).await.expect("allowed by default");
    link(&w, guest, guest_dir).await.expect("no rule yet");
    let mut fields = crate::deny("Guests may not share outside", &["files.share.link"]);
    fields.principal = Some(Principal::Group(guests.id));
    let guest_rule = crate::rule(&w.cloud, root, &fields).await;
    assert!(matches!(
        link(&w, guest, guest_dir).await,
        Err(Error::Forbidden)
    ));
    let shares = w.cloud.shares();
    let given = shares.of_node(guest, guest_dir).await;
    let given = given.expect("shares").remove(0);
    let update = |user, share| {
        let editor = terms(Permissions::EDITOR);
        shares.update(user, share, editor)
    };
    assert!(matches!(
        update(guest, given.id).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(update(ann, given.id).await, Err(Error::NotFound)));
    link(&w, ann, ann_dir).await.expect("others are unaffected");
    w.cloud
        .iam
        .delete_rule(&w.cloud.by(root), guest_rule.id)
        .await
        .expect("delete");
    link(&w, guest, guest_dir).await.expect("rule gone");
    let off = crate::deny("External sharing off", &["files.share.link"]);
    crate::rule(&w.cloud, root, &off).await;
    assert!(matches!(
        link(&w, ann, ann_dir).await,
        Err(Error::Forbidden)
    ));
    let explained = w
        .cloud
        .iam
        .explain(&w.cloud.by(root), ann, "files.share.link", Resource::SYSTEM)
        .await
        .expect("explain");
    assert!(!explained.decision.allowed);
}
