use acloud_core::Error;
use acloud_core::collections::{Kind, Role};
use acloud_core::iam::{Condition, Resource, RuleFields};
use sqlx::PgPool;

use crate::kit::*;

fn below(role: &str, scope: Resource) -> RuleFields {
    RuleFields {
        condition: Condition::RoleBelow(role.to_owned()),
        ..crate::scoped(
            crate::deny(
                &format!("No writing below {role}"),
                &["collections.items.write"],
            ),
            scope,
        )
    }
}

#[sqlx::test]
async fn a_rule_can_name_a_lower_role_and_a_scope(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let amy = user(&w, "amy").await;
    let editor = user(&w, "editor").await;
    let manager = user(&w, "manager").await;
    let one = calendar(&w, ann).await;
    calendar(&w, amy).await;
    for owner in [ann, amy] {
        share(&w, owner, editor, Role::Edit).await;
    }
    share(&w, ann, manager, Role::Manage).await;
    let harmless = crate::rule(&w.cloud, root, &below("edit", one)).await;
    assert!(grants(&w, editor, "ann").await[1], "edit is not below edit");
    w.cloud
        .iam
        .delete_rule(root, harmless.id)
        .await
        .expect("delete");
    crate::rule(&w.cloud, root, &below("manage", one)).await;
    assert!(!grants(&w, editor, "ann").await[1]);
    assert!(grants(&w, manager, "ann").await[1]);
    assert!(
        grants(&w, editor, "amy").await[1],
        "the scope leaves the other calendar alone"
    );
}

#[sqlx::test]
async fn conditions_and_scopes_that_make_no_sense_are_refused(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let one = calendar(&w, ann).await;
    let book = collection(&w, ann, Kind::AddressBook, "contacts").await;
    let gone = Resource {
        id: one.id + book.id + 1000,
        ..one
    };
    let allow = RuleFields {
        effect: acloud_core::iam::Effect::Allow,
        ..below("edit", one)
    };
    let foreign_scope = crate::scoped(crate::deny("x", &["files.node.delete"]), one);
    for fields in [
        below("viewer", one),
        below("edit", gone),
        below("edit", Resource::SYSTEM),
        allow,
        foreign_scope,
        crate::deny(
            "two apps",
            &["files.node.delete", "collections.items.write"],
        ),
    ] {
        let refused = w.cloud.iam.create_rule(root, &fields).await;
        assert!(matches!(refused, Err(Error::Invalid { .. })), "{fields:?}");
    }
}
