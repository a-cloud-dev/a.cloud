use acloud_base::{ADMINISTER, Ctx, Error};
use acloud_core::agents::{READ, WRITE};
use acloud_core::iam::catalogue::{ACTIONS, roles_of};
use acloud_core::iam::{Principal, Resource};
use sqlx::PgPool;

use crate::agents::token;
use crate::kit::*;

async fn administers(w: &World, ctx: Ctx<'_>) -> bool {
    let mut connection = w.cloud.base.connection().await.expect("connection");
    let outcome = ctx.require(&mut connection, ADMINISTER).await;
    assert!(matches!(outcome, Ok(()) | Err(Error::Forbidden)));
    outcome.is_ok()
}

async fn change(w: &World, statement: &'static str, id: i64) {
    let done = sqlx::query(statement).bind(id).execute(&w.db).await;
    done.expect("change");
}

#[sqlx::test]
async fn it_follows_from_being_an_administrator_and_nothing_else(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let iam = &w.cloud.iam;

    assert!(administers(&w, Ctx::person(root, iam)).await);
    assert!(!administers(&w, Ctx::person(ann, iam)).await);

    change(
        &w,
        "UPDATE users SET is_disabled = TRUE WHERE id = $1",
        root,
    )
    .await;
    assert!(!administers(&w, Ctx::person(root, iam)).await);
}

#[sqlx::test]
async fn a_rule_that_cuts_an_administrator_leaves_it(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let cut = crate::deny("no writing", &["files.node.update"]);
    crate::rule(&w.cloud, root, &cut).await;

    assert!(administers(&w, Ctx::person(root, &w.cloud.iam)).await);
}

#[sqlx::test]
async fn no_rule_or_role_can_name_it(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let grant = crate::allow("sneaky", &[ADMINISTER], Principal::User(ann));
    let refusal = crate::deny("lockout", &[ADMINISTER]);

    for fields in [grant, refusal] {
        let saved = w.cloud.iam.create_rule(&w.cloud.by(root), &fields).await;
        assert!(matches!(saved, Err(Error::Invalid { .. })));
    }
    assert!(ACTIONS.iter().all(|action| action.id != ADMINISTER));
    assert!(
        ACTIONS
            .iter()
            .flat_map(|action| roles_of(action.ladder))
            .all(|role| !role.actions.contains(&ADMINISTER))
    );
    assert!(!iam_allows(&w, ann).await);
}

async fn iam_allows(w: &World, person: i64) -> bool {
    let decided = w
        .cloud
        .iam
        .decide(person, ADMINISTER, Resource::SYSTEM)
        .await;
    decided.is_ok_and(|decision| decision.allowed)
}

#[sqlx::test]
async fn an_agent_and_a_link_never_have_it(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let iam = &w.cloud.iam;
    let link = Ctx {
        actor: acloud_base::Actor::Link(1),
        ..Ctx::person(root, iam)
    };

    let token = token(&w, root, READ | WRITE).await;
    assert!(!administers(&w, Ctx::agent(root, Some(token), iam)).await);
    assert!(!administers(&w, Ctx::agent(root, None, iam)).await);
    assert!(!administers(&w, link).await);
}
