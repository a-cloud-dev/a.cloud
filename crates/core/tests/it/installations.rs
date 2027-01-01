use acloud_core::installations::{Begun, State, Wanted};
use acloud_core::servers::Line;
use serde_json::json;
use sqlx::PgPool;
use std::collections::BTreeSet;

use crate::common::world;

const ANNA: i64 = 1;
const BEN: i64 = 2;

fn wanted(actor: i64, request: &str) -> Wanted<'_> {
    Wanted {
        app: "dev.example.notes",
        name: "Notes",
        actor,
        request,
    }
}

#[sqlx::test]
async fn an_installation_runs_once_and_is_told_to_the_one_who_asked(db: PgPool) {
    let w = world(db.clone());
    let one = &w.cloud.installations;
    let begin = async |actor, request, server| {
        let begun = one.begin(wanted(actor, request), server).await;
        begun.unwrap()
    };
    let done = json!({"kind": "installed"});

    assert_eq!(begin(ANNA, "first", "worker-one").await, Begun::Here);
    assert_eq!(
        begin(ANNA, "first", "worker-two").await,
        Begun::Before(State::Running)
    );
    assert_eq!(begin(BEN, "second", "worker-two").await, Begun::Another);

    let first = wanted(ANNA, "first");
    one.end(first, "worker-two", &json!("wrong")).await.unwrap();
    assert_eq!(one.state(first.app).await.unwrap(), Some(State::Running));
    one.end(first, "worker-one", &done).await.unwrap();

    assert!(one.show_to(BEN).await.unwrap().is_empty());
    let shown = one.show_to(ANNA).await.unwrap();
    assert_eq!(shown[0].state, State::Over(done));
    assert!(one.show_to(ANNA).await.unwrap().is_empty());
    assert_eq!(begin(ANNA, "first", "worker-two").await, Begun::Here);
}

#[sqlx::test]
async fn an_installation_of_a_server_that_is_gone_can_be_asked_for_again(db: PgPool) {
    let w = world(db.clone());
    let one = &w.cloud.installations;
    let line = Line {
        version: "0.8.5".to_owned(),
        zone: None,
        store: "s3:files".to_owned(),
        connections: 32,
        pool: String::new(),
        work: BTreeSet::new(),
    };
    w.cloud.servers.join(line).await.unwrap();
    let server = w.cloud.servers.name();
    let asked = wanted(ANNA, "first");
    assert_eq!(one.begin(asked, &server).await.unwrap(), Begun::Here);

    w.cloud.servers.leave().await.unwrap();

    assert_eq!(one.state(asked.app).await.unwrap(), Some(State::Stopped));
    assert_eq!(one.begin(asked, "worker-two").await.unwrap(), Begun::Here);
}
