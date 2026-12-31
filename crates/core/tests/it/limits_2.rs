use crate::common::*;
use acloud_base::Error;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use std::time::{Duration, Instant};

#[sqlx::test]
async fn waiting_for_an_owner_lock_does_not_pin_the_pool(db: PgPool) {
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .acquire_timeout(Duration::from_secs(10))
        .connect_with((*db.connect_options()).clone())
        .await
        .unwrap();
    let w = world(pool);
    let (a, b) = (user(&w, "a").await, user(&w, "b").await);
    let (root_a, root_b) = (root_id(&w, a).await, root_id(&w, b).await);
    let mut holder = db.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)::text")
        .bind(a)
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let mut writers = Vec::new();
    for index in 0..20 {
        let files = w.cloud.files();
        writers.push(tokio::spawn(async move {
            files
                .create_dir(a, root_a, &format!("d{index}"))
                .await
                .map(|_| ())
        }));
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    let started = Instant::now();
    assert!(w.cloud.files().find(b, root_b).await.is_ok());
    assert!(w.cloud.files().create_dir(b, root_b, "mine").await.is_ok());
    assert!(started.elapsed() < Duration::from_secs(30));
    holder.commit().await.unwrap();
    for writer in writers {
        writer.await.unwrap().unwrap();
    }
}

#[sqlx::test]
async fn deleting_a_user_waits_for_the_owner_lock(db: PgPool) {
    let w = world(db);
    let admin = user(&w, "root").await;
    sqlx::query("UPDATE users SET is_admin = TRUE WHERE id = $1")
        .bind(admin)
        .execute(&w.db)
        .await
        .unwrap();
    let victim = user(&w, "victim").await;
    let mut holder = w.db.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)::text")
        .bind(victim)
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let users = w.cloud.users.clone();
    let deleting = tokio::spawn(async move {
        users
            .delete(&acloud_core::iam::By::System("test"), victim)
            .await
    });
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(!deleting.is_finished());
    holder.commit().await.unwrap();
    deleting.await.unwrap().unwrap();
    assert!(matches!(
        w.cloud.users.find(victim).await,
        Err(Error::NotFound)
    ));
}
