use acloud_base::Error;
use acloud_files::Permissions;
use acloud_files::shares::{Grantee, SharedWith};
use sqlx::PgPool;

use crate::kit::*;

#[sqlx::test]
async fn turning_external_sharing_off_also_closes_the_links_that_already_exist(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let ann_root = root_id(&w, ann).await;
    let folder = dir(&w, ann, ann_root, "d").await.node.id;
    let made = w
        .cloud
        .shares()
        .create(ann, folder, Grantee::Link, terms(Permissions::READ))
        .await
        .expect("link");
    let SharedWith::Link { token, .. } = made.with else {
        panic!("not a link");
    };
    w.cloud.shares().open_link(&token).await.expect("open");
    let off = crate::deny("External sharing off", &["files.share.link"]);
    let rule = crate::rule(&w.cloud, root, &off).await;
    for attempt in [
        w.cloud.shares().open_link(&token).await.map(|_| ()),
        w.cloud.shares().link_entry(&token, &[]).await.map(|_| ()),
        w.cloud
            .shares()
            .link_children(&token, folder)
            .await
            .map(|_| ()),
    ] {
        assert!(matches!(attempt, Err(Error::NotFound)));
    }
    w.cloud
        .iam
        .delete_rule(&w.cloud.by(root), rule.id)
        .await
        .expect("delete");
    w.cloud
        .shares()
        .open_link(&token)
        .await
        .expect("open again");
}
