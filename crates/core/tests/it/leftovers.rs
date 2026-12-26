use acloud_base::secret::random_token;
use acloud_core::testing::app_data::tables_that_take_rows_of_absent_apps;
use acloud_core::testing::create_database;
use sqlx::PgPool;

#[sqlx::test]
async fn a_database_whose_name_carries_no_timestamp_is_never_dropped(db: PgPool) {
    let name = format!("acloud_t_nostamp_{}", random_token(10).to_lowercase());
    sqlx::query(&format!("CREATE DATABASE \"{name}\""))
        .execute(&db)
        .await
        .unwrap();
    let base = std::env::var("DATABASE_URL").unwrap();

    let scratch = create_database(&base).await.unwrap();

    let found: i64 = sqlx::query_scalar("SELECT count(*) FROM pg_database WHERE datname = $1")
        .bind(&name)
        .fetch_one(&db)
        .await
        .unwrap();
    sqlx::query(&format!("DROP DATABASE \"{name}\""))
        .execute(&db)
        .await
        .unwrap();
    drop(scratch);
    assert_eq!(found, 1);
}

#[sqlx::test]
async fn every_table_of_app_rows_refuses_an_app_that_is_not_installed(db: PgPool) {
    let unguarded = tables_that_take_rows_of_absent_apps(&db).await.unwrap();

    assert_eq!(unguarded, Vec::<String>::new());
}
