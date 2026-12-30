use std::time::Duration;

use acloud_base::Error;
use acloud_people::guesses::Place;
use sqlx::PgPool;

use crate::common::*;

async fn somebody_waits(db: &PgPool) {
    loop {
        let waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM pg_stat_activity
             WHERE datname = current_database() AND wait_event_type = 'Lock')",
        )
        .fetch_one(db)
        .await
        .unwrap();
        if waiting {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[sqlx::test]
async fn ending_access_while_an_app_password_is_noted_does_not_deadlock(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let (token, _) = w.cloud.tokens.issue(ann, "phone").await.unwrap();
    sqlx::query(
        "INSERT INTO account_places (user_id, place, kind, seen_at)
         VALUES ($1, '\\x01', 'app-network', 0)",
    )
    .bind(ann)
    .execute(&w.db)
    .await
    .unwrap();
    let mut noting = w.db.begin().await.unwrap();
    sqlx::query("SELECT id FROM app_tokens WHERE id = $1 FOR KEY SHARE")
        .bind(token.id)
        .execute(&mut *noting)
        .await
        .unwrap();
    let pool = w.db.clone();
    let ending = tokio::spawn(async move {
        let mut tx = pool.begin().await.unwrap();
        acloud_people::sessions::end_all(&mut tx, ann).await?;
        tx.commit().await?;
        Ok::<_, Error>(())
    });
    somebody_waits(&w.db).await;

    let noted = sqlx::query("UPDATE account_places SET seen_at = 1 WHERE user_id = $1")
        .bind(ann)
        .execute(&mut *noting)
        .await;

    assert!(noted.is_ok(), "{noted:?}");
    noting.commit().await.unwrap();
    ending.await.unwrap().unwrap();
}

#[sqlx::test]
async fn an_app_password_is_noted_while_the_account_is_held_without_deadlock(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let (token, _) = w.cloud.tokens.issue(ann, "phone").await.unwrap();
    let mut holding = w.db.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
        .bind(ann)
        .execute(&mut *holding)
        .await
        .unwrap();
    let cloud = w.cloud.clone();
    let noting = tokio::spawn(async move {
        let places = [Place::app_network("192.0.2.30").unwrap()];
        let guesses = &cloud.identity.guesses;
        guesses.know_by_app_password(ann, token.id, &places).await
    });
    somebody_waits(&w.db).await;

    let ended = sqlx::query("DELETE FROM app_tokens WHERE id = $1")
        .bind(token.id)
        .execute(&mut *holding)
        .await;

    assert!(ended.is_ok(), "{ended:?}");
    holding.commit().await.unwrap();
    noting.await.unwrap().unwrap();
}
