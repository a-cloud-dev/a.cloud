use std::borrow::Cow;

use acloud_apps::registries;
use acloud_core::testing::create_database;
use sqlx::migrate::Migrator;
use sqlx::{Connection, PgConnection};

const NEWEST_BEFORE_WITHDRAWALS: i64 = 1550;

async fn upgraded(newest: i64, before: &str, after: &str) -> Vec<(String, String, String)> {
    let made = create_database(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let mut database = PgConnection::connect(&made.url).await.unwrap();
    let all = sqlx::migrate!();
    let known = all.iter().filter(|one| one.version <= newest);
    Migrator {
        migrations: Cow::Owned(known.cloned().collect()),
        ..Migrator::DEFAULT
    }
    .run(&mut database)
    .await
    .unwrap();
    sqlx::raw_sql(before).execute(&mut database).await.unwrap();
    all.run(&mut database).await.unwrap();
    sqlx::raw_sql(after).execute(&mut database).await.unwrap();
    let kept = registries::list(&mut database).await.unwrap();
    kept.into_iter()
        .map(|one| (one.id, one.name, one.etag))
        .collect()
}

#[tokio::test]
async fn a_source_read_before_the_update_is_read_anew() {
    let read = "UPDATE plugin_registries SET etag = 'seen', synced_at = 1";

    let kept = upgraded(NEWEST_BEFORE_WITHDRAWALS, read, "").await;

    assert_eq!(kept[0].2, "");
}

#[tokio::test]
async fn what_an_older_server_reads_after_the_update_is_read_anew() {
    let read = "UPDATE plugin_registries SET etag = 'seen', synced_at = 1";

    let kept = upgraded(NEWEST_BEFORE_WITHDRAWALS, "", read).await;

    assert_eq!(kept[0].2, "");
}
