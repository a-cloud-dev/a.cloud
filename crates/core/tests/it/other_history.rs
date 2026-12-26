use acloud_core::testing::create_database;
use acloud_core::{Cloud, CloudConfig};
use sqlx::{Connection, PgConnection};

#[tokio::test(flavor = "multi_thread")]
async fn a_database_of_an_earlier_version_is_refused_and_left_alone() {
    let made = create_database(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let data = tempfile::tempdir().unwrap();
    let config = CloudConfig {
        database_url: made.url.clone(),
        data: data.path().to_path_buf(),
        max_connections: 2,
        app_key: "a key only of the tests".to_owned(),
    };
    Cloud::open(&config).await.unwrap();
    let mut database = PgConnection::connect(&made.url).await.unwrap();
    sqlx::raw_sql(
        "UPDATE _sqlx_migrations SET checksum = '\\x00';
         CREATE TABLE kept (note text);
         INSERT INTO kept VALUES ('mine');",
    )
    .execute(&mut database)
    .await
    .unwrap();

    let refused = Cloud::open(&config).await.err().unwrap().to_string();

    assert!(refused.contains("migration 1"), "{refused}");
    let note: String = sqlx::query_scalar("SELECT note FROM kept")
        .fetch_one(&mut database)
        .await
        .unwrap();
    assert_eq!(note, "mine");
}
