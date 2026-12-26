use acloud_core::files::Permissions;
use acloud_core::iam::Principal;
use sqlx::PgPool;

use crate::kit::*;

const ACTIONS: [&str; 3] = ["files.node.read", "files.node.update", "files.node.share"];

#[sqlx::test]
async fn the_explanation_matches_what_each_person_really_gets(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let resource = note(&w, ann).await;
    let mut people = Vec::new();
    for (name, permissions) in [
        ("vic", Permissions::VIEWER),
        ("ed", Permissions::EDITOR),
        ("ada", Permissions::ALL),
    ] {
        let id = user(&w, name).await;
        share(&w, ann, resource, id, permissions).await;
        people.push((name, id));
    }
    people.push(("stranger", user(&w, "stranger").await));
    let mut deny = crate::deny("No writing", &["files.node.update"]);
    deny.principal = Some(Principal::User(people[1].1));
    let made = crate::rule(&w.cloud, root, &deny).await;
    for (name, id) in people {
        let really = rights(&w, id, resource).await;
        for (action, done) in ACTIONS.into_iter().zip(really) {
            let explained = w
                .cloud
                .iam
                .explain(&w.cloud.by(root), id, action, resource)
                .await
                .expect("explain");
            assert_eq!(explained.decision.allowed, done, "{name} {action}");
            let is_denied = name == "ed" && action == "files.node.update";
            assert_eq!(
                explained.decision.denying_rule(),
                is_denied.then_some(made.id)
            );
        }
    }
}

#[sqlx::test]
async fn who_can_lists_exactly_the_people_the_real_checks_let_through(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let cy = user(&w, "cy").await;
    let resource = note(&w, ann).await;
    share(&w, ann, resource, ben, Permissions::EDITOR).await;
    share(&w, ann, resource, cy, Permissions::VIEWER).await;
    let team = group(&w, "core", &[cy]).await;
    let write = "files.node.update";
    let allow = crate::allow("core edits", &[write], Principal::Group(team));
    crate::rule(&w.cloud, root, &allow).await;
    let found = w
        .cloud
        .iam
        .who_can(&w.cloud.by(root), write, resource)
        .await
        .expect("who");
    let mut names: Vec<&str> = found.iter().map(|f| f.person.username.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["ann", "ben", "cy"]);
    let cy_entry = found.iter().find(|f| f.person.id == cy).expect("cy");
    assert!(cy_entry.decision.steps.iter().any(|s| s.rule.is_some()));
    assert!(rights(&w, cy, resource).await[1]);
}
