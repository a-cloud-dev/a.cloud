use acloud_base::Error;
use acloud_core::files::Permissions;
use acloud_core::iam::{Condition, Effect, Resource, RuleFields};
use sqlx::PgPool;

use crate::kit::*;

fn below(role: &str) -> RuleFields {
    RuleFields {
        condition: Condition::RoleBelow(role.to_owned()),
        ..crate::deny(&format!("No writing below {role}"), &["files.node.update"])
    }
}

#[sqlx::test]
async fn a_rule_can_name_a_lower_role(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let editor = user(&w, "editor").await;
    let manager = user(&w, "manager").await;
    let note = note(&w, ann).await;
    share(&w, ann, note, editor, Permissions::EDITOR).await;
    share(&w, ann, note, manager, Permissions::ALL).await;
    let harmless = crate::rule(&w.cloud, root, &below("editor")).await;
    assert!(
        rights(&w, editor, note).await[1],
        "editor is not below editor"
    );
    w.cloud
        .iam
        .delete_rule(&w.cloud.by(root), harmless.id)
        .await
        .expect("delete");
    crate::rule(&w.cloud, root, &below("full")).await;
    assert!(!rights(&w, editor, note).await[1]);
    assert!(rights(&w, manager, note).await[1]);
}

#[sqlx::test]
async fn conditions_and_scopes_that_make_no_sense_are_refused(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let note = note(&w, ann).await;
    let allow = RuleFields {
        effect: Effect::Allow,
        ..below("editor")
    };
    for fields in [
        below("manage"),
        allow,
        crate::scoped(below("editor"), note),
        crate::scoped(below("editor"), Resource::SYSTEM),
        crate::deny("two apps", &["files.node.delete", "mail.mailbox.send"]),
    ] {
        let refused = w.cloud.iam.create_rule(&w.cloud.by(root), &fields).await;
        assert!(matches!(refused, Err(Error::Invalid { .. })), "{fields:?}");
    }
}
