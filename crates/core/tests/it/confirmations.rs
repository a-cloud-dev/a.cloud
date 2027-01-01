use acloud_core::confirmations::Unconfirmed;
use acloud_core::iam::By;
use acloud_core::testing::aging::{age_confirmations, kept_confirmations};
use acloud_core::users::deletion::Fate;
use serde_json::json;
use sqlx::PgPool;

use crate::common::{user, world};

const TEST: By<'static> = By::System("test");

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

#[sqlx::test]
async fn what_was_asked_goes_with_the_person_who_is_deleted(db: PgPool) {
    let w = world(db.clone());
    let (anna, ben) = (user(&w, "anna").await, user(&w, "ben").await);
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(ben)
        .execute(&db)
        .await
        .unwrap();
    for person in [anna, ben] {
        w.cloud
            .confirmations
            .keep(person, &call("move"))
            .await
            .unwrap();
    }

    let users = &w.cloud.users;
    users.remove(&TEST, anna, Fate::Keep, 30).await.unwrap();
    acloud_core::testing::leaving::erase(users, anna)
        .await
        .unwrap();

    assert_eq!(kept_confirmations(&db).await.unwrap(), 1);
}
