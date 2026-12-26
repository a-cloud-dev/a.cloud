use acloud_platform::testing::app_data::tables_that_take_rows_of_absent_apps;
use sqlx::PgPool;

#[sqlx::test(migrations = "../core/migrations")]
async fn every_table_of_app_rows_refuses_an_app_that_is_not_installed(db: PgPool) {
    let unguarded = tables_that_take_rows_of_absent_apps(&db).await.unwrap();

    assert_eq!(unguarded, Vec::<String>::new());
}
