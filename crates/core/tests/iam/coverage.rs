use acloud_core::files::Permissions;
use acloud_core::iam::{Kind as IamKind, Resource};
use sqlx::PgPool;

use crate::kit::*;

#[sqlx::test]
async fn file_explanations_match_the_real_checks(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let viewer = user(&w, "viewer").await;
    let editor = user(&w, "editor").await;
    let ann_root = root_id(&w, ann).await;
    let folder = dir(&w, ann, ann_root, "d").await.node.id;
    let note = file(&w, ann, folder, "n.txt", "x").await.node.id;
    share_with(&w, ann, folder, viewer, Permissions::VIEWER).await;
    share_with(&w, ann, folder, editor, Permissions::EDITOR).await;
    let node = Resource {
        kind: IamKind::Node,
        id: note,
    };
    for (who, may_edit) in [(ann, true), (editor, true), (viewer, false)] {
        for action in ["files.node.update"] {
            let explained = w
                .cloud
                .iam
                .explain(&w.cloud.by(root), who, action, node)
                .await
                .expect("explain");
            assert_eq!(explained.decision.allowed, may_edit, "{who} {action}");
        }
        let explained = w
            .cloud
            .iam
            .explain(&w.cloud.by(root), who, "files.node.read", node)
            .await
            .expect("view");
        assert!(explained.decision.allowed);
        let real = w.cloud.files.find(who, note).await.expect("find");
        assert_eq!(real.permissions.allows(Permissions::UPDATE), may_edit);
    }
    let who = w
        .cloud
        .iam
        .who_can(&w.cloud.by(root), "files.node.delete", node)
        .await
        .expect("who");
    let mut names: Vec<&str> = who.iter().map(|f| f.person.username.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["ann", "editor"]);
    let found = w
        .cloud
        .iam
        .what_can(&w.cloud.by(root), viewer)
        .await
        .expect("what");
    assert!(
        found
            .holdings
            .iter()
            .any(|h| h.resource.kind == IamKind::System)
    );
}

#[sqlx::test]
async fn a_rule_for_the_whole_cloud_shows_up_in_what_can(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let no_links = crate::deny("External sharing off", &["files.share.link"]);
    crate::rule(&w.cloud, root, &no_links).await;
    let found = w
        .cloud
        .iam
        .what_can(&w.cloud.by(root), ann)
        .await
        .expect("what");
    let system = found
        .holdings
        .iter()
        .find(|holding| holding.resource == Resource::SYSTEM)
        .expect("holding");
    assert!(system.denied.contains(&"files.share.link".to_owned()));
}
