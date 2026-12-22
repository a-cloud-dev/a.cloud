use acloud_core::backup::AppKey;
use acloud_core::{Cloud, CloudConfig};
use sqlx::{PgPool, Row};

use crate::kit::*;

const KEY: AppKey<'static> = AppKey {
    value: "base64:test-key-for-the-wiki-tests",
    from_environment: true,
};

#[sqlx::test]
async fn a_backup_with_spaces_home_pages_and_published_versions_restores(db: PgPool) {
    let w = world(db);
    let ann = user(&w, "ann").await;
    let space = space(&w, ann, "BAK").await;
    published(
        &w,
        ann,
        space.id,
        space.home_page_id,
        "Plan",
        "kept across restore",
    )
    .await;
    let dir = tempfile::tempdir().unwrap();
    w.cloud.backups.create(dir.path(), KEY).await.unwrap();

    let url = std::env::var("DATABASE_URL").unwrap();
    let scratch = acloud_core::testing::create_database(&url).await.unwrap();
    let data = tempfile::tempdir().unwrap();
    let other = Cloud::open(&CloudConfig {
        database_url: scratch.url.clone(),
        data: data.path().to_path_buf(),
        max_connections: 4,
    })
    .await
    .unwrap();
    other.backups.restore(dir.path(), KEY).await.unwrap();

    for table in ["wiki_spaces", "wiki_pages", "wiki_versions"] {
        let sql = format!(
            "SELECT COALESCE(string_agg(j, E'\\n' ORDER BY j), '') FROM (SELECT row_to_json(t)::text AS j FROM \"{table}\" t) x"
        );
        let left: String = sqlx::query(&sql).fetch_one(&w.db).await.unwrap().get(0);
        let right: String = sqlx::query(&sql).fetch_one(&other.db).await.unwrap().get(0);
        assert_eq!(left, right, "{table}");
    }
    let home: Option<i64> = sqlx::query_scalar("SELECT home_page_id FROM wiki_spaces")
        .fetch_one(&other.db)
        .await
        .unwrap();
    assert_eq!(home, space.home_page_id);
}
