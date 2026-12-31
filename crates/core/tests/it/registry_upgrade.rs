use std::borrow::Cow;

use acloud_core::testing::create_database;
use sqlx::migrate::Migrator;
use sqlx::{Connection, PgConnection};

const NEWEST_BEFORE_WITHDRAWALS: i64 = 1550;

#[tokio::test]
async fn a_source_read_before_the_update_is_read_anew() {
    let made = create_database(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let mut database = PgConnection::connect(&made.url).await.unwrap();
    let all = sqlx::migrate!();
    let known = all
        .iter()
        .filter(|one| one.version <= NEWEST_BEFORE_WITHDRAWALS);
    Migrator {
        migrations: Cow::Owned(known.cloned().collect()),
        ..Migrator::DEFAULT
    }
    .run(&mut database)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO plugin_registries (id, name, url, public_key_ed25519, etag, synced_at)
         VALUES ('ours', 'Ours', 'https://apps.example/index.json', '', 'seen', 1)",
    )
    .execute(&mut database)
    .await
    .unwrap();

    all.run(&mut database).await.unwrap();

    let etag: String = sqlx::query_scalar("SELECT etag FROM plugin_registries WHERE id = 'ours'")
        .fetch_one(&mut database)
        .await
        .unwrap();
    assert_eq!(etag, "");
}
