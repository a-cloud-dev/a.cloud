use acloud_core::collections::{Kind, Role};
use acloud_core::files::Permissions;
use acloud_core::iam::{Kind as IamKind, Resource};
use sqlx::PgPool;

use crate::kit::*;

#[sqlx::test]
async fn file_and_office_explanations_match_the_real_checks(db: PgPool) {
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
        for action in ["files.node.update", "office.doc.edit"] {
            let explained = w
                .cloud
                .iam
                .explain(root, who, action, node)
                .await
                .expect("explain");
            assert_eq!(explained.decision.allowed, may_edit, "{who} {action}");
        }
        let explained = w
            .cloud
            .iam
            .explain(root, who, "office.doc.view", node)
            .await
            .expect("view");
        assert!(explained.decision.allowed);
        let real = w.cloud.files.find(who, note).await.expect("find");
        assert_eq!(real.permissions.allows(Permissions::UPDATE), may_edit);
    }
    let who = w
        .cloud
        .iam
        .who_can(root, "files.node.delete", node)
        .await
        .expect("who");
    let mut names: Vec<&str> = who.iter().map(|f| f.person.username.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["ann", "editor"]);
    let found = w.cloud.iam.what_can(root, viewer).await.expect("what");
    assert!(
        found
            .holdings
            .iter()
            .any(|h| h.resource.kind == IamKind::System)
    );
}

#[sqlx::test]
async fn calendar_explanations_match_the_real_checks(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let reader = user(&w, "reader").await;
    let writer = user(&w, "writer").await;
    let resource = calendar(&w, ann).await;
    share(&w, ann, reader, Role::View).await;
    share(&w, ann, writer, Role::Edit).await;
    for (who, may_write) in [(reader, false), (writer, true)] {
        let explained = w
            .cloud
            .iam
            .explain(root, who, "collections.items.write", resource)
            .await
            .expect("explain");
        assert_eq!(explained.decision.allowed, may_write);
        assert_eq!(grants(&w, who, "ann").await[1], may_write);
    }
}

#[sqlx::test]
async fn system_and_collection_scoped_rules_show_up_in_what_can_and_who_can(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let one = calendar(&w, ann).await;
    let two = collection(&w, ann, Kind::AddressBook, "contacts").await;
    let write = "collections.items.write";
    let scoped = crate::scoped(crate::deny("No writing in one", &[write]), one);
    crate::rule(&w.cloud, root, &scoped).await;
    let no_links = crate::deny("External sharing off", &["files.share.link"]);
    crate::rule(&w.cloud, root, &no_links).await;
    let found = w.cloud.iam.what_can(root, ann).await.expect("what");
    let holding = |resource| {
        found
            .holdings
            .iter()
            .find(|h| h.resource == resource)
            .expect("holding")
    };
    assert!(holding(one).denied.contains(&write.to_owned()));
    assert!(holding(two).allowed.contains(&write.to_owned()));
    assert!(
        holding(Resource::SYSTEM)
            .denied
            .contains(&"files.share.link".to_owned())
    );
    let who = w.cloud.iam.who_can(root, write, one).await.expect("who");
    assert!(who.is_empty());
    let who = w.cloud.iam.who_can(root, write, two).await.expect("who");
    assert_eq!(who.len(), 1);
    assert_eq!(who[0].person.id, ann);
}
