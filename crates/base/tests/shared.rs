use std::collections::BTreeMap;
use std::time::Duration;

use acloud_base::notices::{Notice, Which, mark_read, mute, notify, received, unread};
use acloud_base::{Db, Result, first_setting, set_settings, settings};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

const SOON: Duration = Duration::from_millis(300);

async fn person(db: &PgPool, name: &str) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "INSERT INTO users (username, display_name, password, created_at)
         VALUES ($1, $1, '', 0) RETURNING id",
    )
    .bind(name)
    .fetch_one(db)
    .await?)
}

async fn single(options: PgConnectOptions) -> Result<Db> {
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(2))
        .connect_with(options)
        .await?;
    Ok(Db::new(pool))
}

fn note<'a>(app: &'a str, title: &'a str) -> Notice<'a> {
    Notice {
        app,
        kind: "note",
        title,
        details: BTreeMap::new(),
        href: Some("/files"),
    }
}

#[sqlx::test(migrations = "../core/migrations")]
async fn settings_are_written_cleared_and_read_together(pool: PgPool) {
    let db = Db::new(pool);
    let mut tx = db.begin();
    set_settings(&mut tx, &[("a", Some("1")), ("b", Some("2"))])
        .await
        .unwrap();
    set_settings(&mut tx, &[("a", Some("3")), ("b", None)])
        .await
        .unwrap();
    assert_eq!(first_setting(&mut tx, "a", "9").await.unwrap(), "3");
    assert_eq!(first_setting(&mut tx, "c", "9").await.unwrap(), "9");
    tx.commit().await.unwrap();

    let mut c = db.connection().await.unwrap();
    let kept = settings(&mut c, &["a", "b", "c"]).await.unwrap();
    assert_eq!(kept.len(), 2);
    assert_eq!(kept["a"], "3");
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_notice_reaches_everybody_who_has_not_muted_the_app(pool: PgPool) {
    let (ann, ben) = (
        person(&pool, "ann").await.unwrap(),
        person(&pool, "ben").await.unwrap(),
    );
    let db = Db::new(pool);
    let mut tx = db.begin();
    mute(&mut tx, ben, "files", true).await.unwrap();
    notify(&mut tx, &[ann, ben], &note("files", &"x".repeat(400)))
        .await
        .unwrap();
    notify(&mut tx, &[ann, ben], &note("mail", "two"))
        .await
        .unwrap();
    for href in ["//evil.example", "/\\evil.example", "https://evil.example"] {
        let outside = Notice {
            href: Some(href),
            ..note("files", "bad")
        };
        assert!(notify(&mut tx, &[ann], &outside).await.is_err());
    }
    mark_read(&mut tx, ann, Which::App("mail")).await.unwrap();
    tx.commit().await.unwrap();

    let mut c = db.connection().await.unwrap();
    let of_ann = received(&mut c, ann, 10, None).await.unwrap();
    assert_eq!(of_ann.len(), 2);
    assert_eq!(of_ann[1].title.len(), 300);
    assert_eq!(unread(&mut c, ann).await.unwrap(), 1);
    assert_eq!(received(&mut c, ben, 10, None).await.unwrap().len(), 1);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn a_dropped_transaction_leaves_no_notice(pool: PgPool) {
    let ann = person(&pool, "ann").await.unwrap();
    let db = Db::new(pool);
    let mut tx = db.begin();
    notify(&mut tx, &[ann], &note("files", "one"))
        .await
        .unwrap();
    drop(tx);
    let mut c = db.connection().await.unwrap();
    assert_eq!(unread(&mut c, ann).await.unwrap(), 0);
}

#[sqlx::test(migrations = "../core/migrations")]
async fn waiting_for_a_turn_takes_no_connection(_: PgPoolOptions, options: PgConnectOptions) {
    let db = single(options).await.unwrap();
    let mut first = db.begin();
    first.hold(&[7]).await.unwrap();
    let waiting = tokio::spawn({
        let db = db.clone();
        async move {
            let mut second = db.begin();
            second.hold(&[7, 7, 3]).await?;
            second.commit().await
        }
    });
    tokio::time::sleep(SOON).await;
    assert!(!waiting.is_finished());
    first.commit().await.unwrap();
    waiting.await.unwrap().unwrap();
}

#[sqlx::test(migrations = false)]
async fn a_transaction_beside_a_connection_of_its_own_task_is_found(
    _: PgPoolOptions,
    options: PgConnectOptions,
) {
    let db = single(options).await.unwrap();
    let _kept = db.connection().await.unwrap();
    let mut tx = db.begin();
    assert!(tx.hold(&[1]).await.is_err());
}

#[sqlx::test(migrations = false)]
async fn two_that_hold_crosswise_do_not_wait_forever(pool: PgPool) {
    let db = Db::new(pool);
    let (mut one, mut two) = (db.begin(), db.begin());
    one.hold(&[1]).await.unwrap();
    two.hold(&[2]).await.unwrap();
    let crossing = async { tokio::join!(one.hold(&[2]), two.hold(&[1])) };
    let (first, second) = tokio::time::timeout(Duration::from_secs(10), crossing)
        .await
        .unwrap();
    assert!(first.is_err() != second.is_err());
}
