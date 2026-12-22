use acloud_core::Error;
use acloud_core::collections::{Kind, Role, home_uri};
use acloud_core::iam::{Principal, Resource};
use sqlx::PgPool;

use crate::kit::*;

const WRITE: &str = "collections.items.write";

#[sqlx::test]
async fn only_site_administrators_edit_rules_and_read_the_explainer(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let resource = calendar(&w, ann).await;
    let made = crate::rule(&w.cloud, root, &crate::deny("x", &[WRITE])).await;
    let iam = &w.cloud.iam;
    assert!(
        matches!(iam.list_rules(ann).await, Err(Error::Forbidden)),
        "even the owner of a calendar may not read rules"
    );
    let fields = crate::deny("mine", &[WRITE]);
    assert!(matches!(
        iam.create_rule(ann, &fields).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        iam.update_rule(ann, made.id, &fields).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        iam.delete_rule(ann, made.id).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        iam.who_can(ann, WRITE, resource).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        iam.what_can(ann, root).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        iam.explain(ann, root, WRITE, resource).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(iam.choices(ann).await, Err(Error::Forbidden)));
}

#[sqlx::test]
async fn the_choices_name_the_whole_cloud_and_the_people(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    user(&w, "ann").await;
    let choices = w.cloud.iam.choices(root).await.expect("choices");
    assert!(
        choices
            .resources
            .iter()
            .any(|(resource, _)| *resource == Resource::SYSTEM)
    );
    let mut names: Vec<&str> = choices.people.iter().map(|p| p.username.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["ann", "root"]);
}

#[sqlx::test]
async fn a_rule_cannot_grant_the_power_to_edit_rules(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let fields = crate::allow("sneaky", &["iam.manage"], Principal::User(ann));
    assert!(matches!(
        w.cloud.iam.create_rule(root, &fields).await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        w.cloud.iam.list_rules(ann).await,
        Err(Error::Forbidden)
    ));
}

#[sqlx::test]
async fn a_rule_cannot_reveal_what_no_grant_shows(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let out = user(&w, "out").await;
    let ann_root = root_id(&w, ann).await;
    let note = file(&w, ann, ann_root, "n.txt", "x").await.node.id;
    calendar(&w, ann).await;
    let calendars = crate::allow(
        "open calendars",
        &["collections.items.read", WRITE],
        Principal::User(out),
    );
    crate::rule(&w.cloud, root, &calendars).await;
    let files = crate::allow("open files", &["files.node.read"], Principal::User(out));
    crate::rule(&w.cloud, root, &files).await;
    assert!(matches!(shared(&w, out, "ann").await, Err(Error::NotFound)));
    assert!(matches!(
        w.cloud.files.find(out, note).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn an_allow_rule_widens_only_what_the_person_can_already_see(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let resource = calendar(&w, ann).await;
    share(&w, ann, ben, Role::View).await;
    assert_eq!(grants(&w, ben, "ann").await, [true, false, false]);
    let fields = crate::allow("ben edits", &[WRITE], Principal::User(ben));
    crate::rule(&w.cloud, root, &crate::scoped(fields, resource)).await;
    assert_eq!(grants(&w, ben, "ann").await, [true, true, false]);
    let again = w
        .cloud
        .collections
        .share_with_user(
            ben,
            Kind::Calendar,
            &home_uri("personal", "ann"),
            ben,
            Role::Manage,
        )
        .await;
    assert!(again.is_err());
}

#[sqlx::test]
async fn deny_beats_allow_and_group_rules_reach_only_members(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let cy = user(&w, "cy").await;
    let resource = calendar(&w, ann).await;
    for who in [ben, cy] {
        share(&w, ann, who, Role::View).await;
    }
    let team = group(&w, "team", &[ben]).await;
    let allow = crate::allow("team writes", &[WRITE], Principal::Group(team));
    crate::rule(&w.cloud, root, &crate::scoped(allow, resource)).await;
    assert!(grants(&w, ben, "ann").await[1]);
    assert!(!grants(&w, cy, "ann").await[1]);
    let mut deny = crate::deny("ben does not", &[WRITE]);
    deny.principal = Some(Principal::User(ben));
    crate::rule(&w.cloud, root, &deny).await;
    assert!(!grants(&w, ben, "ann").await[1]);
}

#[sqlx::test]
async fn built_in_rules_cannot_be_deleted_or_rewritten(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    sqlx::query(
        "INSERT INTO iam_rules (name, effect, actions, builtin_key, created_at, updated_at)
         VALUES ('Fixed', 'deny', ARRAY['files.share.federated'], 'test.fixed', 0, 0)",
    )
    .execute(&w.db)
    .await
    .expect("seed");
    let rules = w.cloud.iam.list_rules(root).await.expect("rules");
    let built_in = rules
        .iter()
        .find(|rule| rule.builtin.is_some())
        .expect("built in");
    assert!(matches!(
        w.cloud.iam.delete_rule(root, built_in.id).await,
        Err(Error::Forbidden)
    ));
    let mut fields = crate::deny("renamed", &["files.node.delete"]);
    fields.enabled = false;
    let kept = w
        .cloud
        .iam
        .update_rule(root, built_in.id, &fields)
        .await
        .expect("update");
    assert_eq!(kept.name, built_in.name);
    assert_eq!(kept.actions, built_in.actions);
    assert!(!kept.enabled);
}
