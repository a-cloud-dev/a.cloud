use acloud_core::collections::{Kind, Role};
use acloud_core::iam::Principal;
use sqlx::PgPool;

use crate::kit::*;

const ACTIONS: [&str; 3] = [
    "collections.items.read",
    "collections.items.write",
    "collections.sharing.manage",
];

#[sqlx::test]
async fn the_explanation_matches_what_each_person_really_gets(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let resource = calendar(&w, ann).await;
    let mut people = Vec::new();
    for (name, role) in [
        ("bea", Role::Busy),
        ("vic", Role::View),
        ("ed", Role::Edit),
        ("ada", Role::Manage),
    ] {
        let id = user(&w, name).await;
        share(&w, ann, id, role).await;
        people.push((name, id));
    }
    people.push(("stranger", user(&w, "stranger").await));
    let deny = crate::deny("No writing", &["collections.items.write"]);
    let mut deny = crate::scoped(deny, resource);
    deny.principal = Some(Principal::User(people[2].1));
    crate::rule(&w.cloud, root, &deny).await;
    for (name, id) in people {
        let really = grants(&w, id, "ann").await;
        for (action, done) in ACTIONS.into_iter().zip(really) {
            let explained = w
                .cloud
                .iam
                .explain(root, id, action, resource)
                .await
                .expect("explain");
            assert_eq!(explained.decision.allowed, done, "{name} {action}");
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
    let resource = calendar(&w, ann).await;
    share(&w, ann, ben, Role::Edit).await;
    share(&w, ann, cy, Role::View).await;
    let team = group(&w, "core", &[cy]).await;
    let write = "collections.items.write";
    let allow = crate::allow("core edits", &[write], Principal::Group(team));
    crate::rule(&w.cloud, root, &crate::scoped(allow, resource)).await;
    let found = w
        .cloud
        .iam
        .who_can(root, write, resource)
        .await
        .expect("who");
    let mut names: Vec<&str> = found.iter().map(|f| f.person.username.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["ann", "ben", "cy"]);
    let cy_entry = found.iter().find(|f| f.person.id == cy).expect("cy");
    assert!(cy_entry.decision.steps.iter().any(|s| s.rule.is_some()));
    assert!(grants(&w, cy, "ann").await[1]);
}

#[sqlx::test]
async fn what_can_shows_roles_and_the_actions_a_rule_took_away(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let managed = calendar(&w, ann).await;
    let viewed = collection(&w, ann, Kind::AddressBook, "contacts").await;
    share(&w, ann, ben, Role::Manage).await;
    w.cloud
        .collections
        .share_with_user(ann, Kind::AddressBook, "contacts", ben, Role::View)
        .await
        .expect("share");
    let manage = "collections.sharing.manage";
    let deny = crate::scoped(crate::deny("No sharing on", &[manage]), managed);
    crate::rule(&w.cloud, root, &deny).await;
    let found = w.cloud.iam.what_can(root, ben).await.expect("what");
    let holding = |resource| {
        found
            .holdings
            .iter()
            .find(|h| h.resource == resource)
            .expect("holding")
    };
    assert_eq!(holding(managed).role, "manage");
    assert!(holding(managed).denied.contains(&manage.to_owned()));
    assert!(
        holding(managed)
            .allowed
            .contains(&"collections.items.write".to_owned())
    );
    assert_eq!(holding(viewed).role, "view");
    assert_eq!(holding(viewed).allowed, ["collections.items.read"]);
}
