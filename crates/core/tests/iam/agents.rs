use acloud_base::{ADMINISTRATION, Actor, Gate, Lens, Verdict};
use acloud_core::agents::{READ, WRITE};
use acloud_core::iam::Resource;
use acloud_core::iam::catalogue::{ACTIONS, MANAGE};
use acloud_files::Permissions;
use sqlx::PgPool;

use crate::kit::*;

pub async fn token(w: &World, person: i64, scopes: i32) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO agent_tokens (user_id, name, token_hash, scopes, created_at, expires_at)
         VALUES ($1, 'agent', sha256(random()::text::bytea), $2, 0, 9999999999) RETURNING id",
    )
    .bind(person)
    .bind(scopes)
    .fetch_one(&w.db)
    .await
    .expect("token")
}

fn person_of(actor: Actor) -> i64 {
    actor.account().expect("an account")
}

async fn allowed(w: &World, actor: Actor) -> Vec<&'static str> {
    let mut connection = w.cloud.base.connection().await.expect("connection");
    let mut found = Vec::new();
    let of_the_site = |id| w.cloud.iam.decide(person_of(actor), id, Resource::SYSTEM);
    for action in ACTIONS {
        if of_the_site(action.id).await.is_err() {
            continue;
        }
        let answer = w.cloud.iam.allows(&mut connection, actor, action.id).await;
        if answer.expect("answer") == Verdict::Allowed {
            found.push(action.id);
        }
    }
    found
}

async fn seen(w: &World, actor: Actor) -> Vec<i32> {
    let mut connection = w.cloud.base.connection().await.expect("connection");
    let lenses = w.cloud.iam.lenses(&mut connection, &[actor]).await;
    let found: Vec<Lens> = lenses.expect("lenses");
    found[0].table().to_vec()
}

#[sqlx::test]
async fn an_agent_gets_what_its_token_gets_and_no_more(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let ann = user(&w, "ann").await;
    let cut = crate::deny("no deleting", &["files.node.delete"]);
    crate::rule(&w.cloud, root, &cut).await;
    let person = Actor::Person(ann);
    let writer = token(&w, ann, READ | WRITE).await;
    let reader = token(&w, ann, READ).await;
    let writing = Actor::Agent {
        person: ann,
        token: Some(writer),
    };
    let reading = Actor::Agent {
        person: ann,
        token: Some(reader),
    };

    assert_eq!(allowed(&w, writing).await, allowed(&w, person).await);
    assert_eq!(seen(&w, writing).await, seen(&w, person).await);
    assert!(!allowed(&w, person).await.is_empty());
    assert!(allowed(&w, reading).await.is_empty());
    let read_only = seen(&w, person)
        .await
        .into_iter()
        .map(|held| held & Permissions::READ.bits())
        .collect::<Vec<_>>();
    assert_eq!(seen(&w, reading).await, read_only);
}

#[sqlx::test]
async fn no_agent_ever_administers_whoever_it_acts_for(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let writer = token(&w, root, READ | WRITE).await;
    let mut connection = w.cloud.base.connection().await.expect("connection");
    let iam = &w.cloud.iam;

    assert!(ADMINISTRATION.contains(&MANAGE));
    for action in ADMINISTRATION {
        let person = iam.allows(&mut connection, Actor::Person(root), action);
        assert_eq!(person.await.expect("answer"), Verdict::Allowed, "{action}");
        for token in [Some(writer), None] {
            let agent = Actor::Agent {
                person: root,
                token,
            };
            let answer = iam.allows(&mut connection, agent, action).await;
            assert_ne!(answer.expect("answer"), Verdict::Allowed, "{action}");
        }
    }
}

#[sqlx::test]
async fn the_assistant_acts_under_the_rules_of_the_person(db: PgPool) {
    let w = world(db);
    let root = site_admin(&w, "root").await;
    let cut = crate::deny("no deleting", &["files.node.delete"]);
    crate::rule(&w.cloud, root, &cut).await;
    let assistant = Actor::Agent {
        person: root,
        token: None,
    };
    let person = Actor::Person(root);

    let mut own = allowed(&w, person).await;
    own.retain(|action| !ADMINISTRATION.contains(action));
    assert_eq!(allowed(&w, assistant).await, own);
    assert_eq!(seen(&w, assistant).await, seen(&w, person).await);
}

#[sqlx::test]
async fn a_token_that_ended_or_belongs_to_another_gets_nothing(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let ben = user(&w, "ben").await;
    let ended = token(&w, ann, READ | WRITE).await;
    let theirs = token(&w, ben, READ | WRITE).await;
    sqlx::query("UPDATE agent_tokens SET revoked_at = 1 WHERE id = $1")
        .bind(ended)
        .execute(&w.db)
        .await
        .expect("revoke");

    for token in [ended, theirs] {
        let actor = Actor::Agent {
            person: ann,
            token: Some(token),
        };
        assert!(allowed(&w, actor).await.is_empty());
        assert_eq!(seen(&w, actor).await, [0; 32].to_vec());
    }
}
