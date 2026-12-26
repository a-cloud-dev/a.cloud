use acloud_base::Error;
use acloud_core::files::Permissions;
use acloud_core::iam::{Principal, Resource};
use sqlx::PgPool;

use crate::kit::*;

const WRITE: &str = "files.node.update";

#[sqlx::test]
async fn only_site_administrators_edit_rules_and_read_the_explainer(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let resource = note(&w, ann).await;
    let made = crate::rule(&w.cloud, root, &crate::deny("x", &[WRITE])).await;
    let iam = &w.cloud.iam;
    assert!(
        matches!(
            iam.list_rules(&w.cloud.by(ann)).await,
            Err(Error::Forbidden)
        ),
        "even the owner of a file may not read rules"
    );
    let fields = crate::deny("mine", &[WRITE]);
    assert!(matches!(
        iam.create_rule(&w.cloud.by(ann), &fields).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        iam.update_rule(&w.cloud.by(ann), made.id, &fields).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        iam.delete_rule(&w.cloud.by(ann), made.id).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        iam.who_can(&w.cloud.by(ann), WRITE, resource).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        iam.what_can(&w.cloud.by(ann), root).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        iam.explain(&w.cloud.by(ann), root, WRITE, resource).await,
        Err(Error::Forbidden)
    ));
    assert!(matches!(
        iam.choices(&w.cloud.by(ann)).await,
        Err(Error::Forbidden)
    ));
}

#[sqlx::test]
async fn the_choices_name_the_whole_cloud_and_the_people(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    user(&w, "ann").await;
    let choices = w
        .cloud
        .iam
        .choices(&w.cloud.by(root))
        .await
        .expect("choices");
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
        w.cloud.iam.create_rule(&w.cloud.by(root), &fields).await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        w.cloud.iam.list_rules(&w.cloud.by(ann)).await,
        Err(Error::Forbidden)
    ));
}

#[sqlx::test]
async fn a_rule_cannot_reveal_what_no_grant_shows(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let out = user(&w, "out").await;
    let note = note(&w, ann).await;
    let open = crate::allow(
        "open files",
        &["files.node.read", WRITE],
        Principal::User(out),
    );
    crate::rule(&w.cloud, root, &open).await;
    assert!(matches!(
        w.cloud.files.find(out, note.id).await,
        Err(Error::NotFound)
    ));
}

#[sqlx::test]
async fn an_allow_rule_widens_only_what_the_person_can_already_see(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let note = note(&w, ann).await;
    share(&w, ann, note, ben, Permissions::VIEWER).await;
    assert_eq!(rights(&w, ben, note).await, [true, false, false]);
    let fields = crate::allow("ben edits", &[WRITE], Principal::User(ben));
    crate::rule(&w.cloud, root, &fields).await;
    assert_eq!(rights(&w, ben, note).await, [true, true, false]);
}

#[sqlx::test]
async fn deny_beats_allow_and_group_rules_reach_only_members(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let cy = user(&w, "cy").await;
    let note = note(&w, ann).await;
    for who in [ben, cy] {
        share(&w, ann, note, who, Permissions::VIEWER).await;
    }
    let team = group(&w, "team", &[ben]).await;
    let allow = crate::allow("team writes", &[WRITE], Principal::Group(team));
    crate::rule(&w.cloud, root, &allow).await;
    assert!(rights(&w, ben, note).await[1]);
    assert!(!rights(&w, cy, note).await[1]);
    let mut deny = crate::deny("ben does not", &[WRITE]);
    deny.principal = Some(Principal::User(ben));
    crate::rule(&w.cloud, root, &deny).await;
    assert!(!rights(&w, ben, note).await[1]);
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
    let rules = w
        .cloud
        .iam
        .list_rules(&w.cloud.by(root))
        .await
        .expect("rules");
    let built_in = rules
        .iter()
        .find(|rule| rule.builtin.is_some())
        .expect("built in");
    assert!(matches!(
        w.cloud
            .iam
            .delete_rule(&w.cloud.by(root), built_in.id)
            .await,
        Err(Error::Forbidden)
    ));
    let mut fields = crate::deny("renamed", &["files.node.delete"]);
    fields.enabled = false;
    let kept = w
        .cloud
        .iam
        .update_rule(&w.cloud.by(root), built_in.id, &fields)
        .await
        .expect("update");
    assert_eq!(kept.name, built_in.name);
    assert_eq!(kept.actions, built_in.actions);
    assert!(!kept.enabled);
}
