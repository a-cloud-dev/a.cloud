use acloud_core::confirmations::Unconfirmed;
use acloud_core::testing::aging::age_confirmations;
use serde_json::json;
use sqlx::PgPool;

use crate::common::{user, world};

fn call(tool: &str) -> Unconfirmed {
    Unconfirmed {
        tool: tool.to_owned(),
        app: "files".to_owned(),
        arguments: json!({"id": 7}),
    }
}

#[sqlx::test]
async fn a_yes_reaches_the_step_on_every_server_and_once(db: PgPool) {
    let (one, two) = (world(db.clone()), world(db));
    let (anna, ben) = (user(&one, "anna").await, user(&one, "ben").await);
    let asked = &one.cloud.confirmations;
    let answered = &two.cloud.confirmations;
    let token = asked.keep(anna, &call("move")).await.unwrap();

    assert_eq!(answered.take(ben, &token).await.unwrap(), None);
    assert_eq!(
        answered.take(anna, &token).await.unwrap(),
        Some(call("move"))
    );
    assert_eq!(asked.take(anna, &token).await.unwrap(), None);
}

#[sqlx::test]
async fn a_step_waits_ten_minutes_and_a_person_has_sixteen(db: PgPool) {
    let w = world(db.clone());
    let anna = user(&w, "anna").await;
    let kept = &w.cloud.confirmations;
    let old = kept.keep(anna, &call("old")).await.unwrap();
    age_confirmations(&db, 601).await.unwrap();
    assert_eq!(kept.take(anna, &old).await.unwrap(), None);

    let first = kept.keep(anna, &call("first")).await.unwrap();
    age_confirmations(&db, 1).await.unwrap();
    for _ in 0..16 {
        kept.keep(anna, &call("later")).await.unwrap();
    }

    assert_eq!(kept.take(anna, &first).await.unwrap(), None);
}
