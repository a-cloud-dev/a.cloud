use std::time::Duration;

use acloud_core::testing::stalling::Stalling;
use acloud_core::testing::{TestDatabase, create_database, waiting_in_a_transaction};
use acloud_core::{Cloud, CloudConfig};
use sqlx::pool::PoolConnection;
use sqlx::{Connection, PgConnection, Postgres, Row};

const FRESH_TABLE: &str = "DROP TABLE IF EXISTS written;
    CREATE TABLE written (one int);
    GRANT INSERT ON written TO PUBLIC";

struct Single {
    _others: Vec<PoolConnection<Postgres>>,
    cloud: Cloud,
    between: Stalling,
    database: TestDatabase,
    _data: tempfile::TempDir,
}

async fn single() -> Single {
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let database = create_database(&base).await.expect("database");
    let between = Stalling::start(&database.url).await.expect("a way there");
    let data = tempfile::tempdir().expect("data directory");
    let config = CloudConfig {
        database_url: between.url.clone(),
        data: data.path().to_owned(),
        max_connections: 4,
        app_key: "a key only of the tests".to_owned(),
    };
    let cloud = Cloud::open(&config).await.expect("cloud");
    let mut others = Vec::new();
    while others.len() < cloud.db.options().get_max_connections() as usize {
        let connection = tokio::time::timeout(Duration::from_secs(20), cloud.db.acquire())
            .await
            .expect("a connection in time");
        others.push(connection.expect("a connection"));
    }
    others.pop();
    Single {
        _others: others,
        cloud,
        between,
        database,
        _data: data,
    }
}

impl Single {
    async fn assert_none_waits_in_a_transaction(&self) {
        let mut open = 1;
        for _ in 0..1000 {
            open = waiting_in_a_transaction(&self.database.url)
                .await
                .expect("the activity");
            if open == 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(open, 0, "a connection waits in a transaction");
    }

    async fn leaves_during(&self, statement: &'static str, work: impl Future<Output = ()>) {
        self.between.hold_answer_to(statement);
        tokio::select! {
            () = work => panic!("{statement} was answered"),
            () = self.between.held() => {}
        }
        self.between.release();
    }

    async fn assert_clean(&self) {
        let is_alone: bool = sqlx::raw_sql("SELECT now() = statement_timestamp()")
            .fetch_one(&self.cloud.db)
            .await
            .and_then(|row| row.try_get(0))
            .expect("the pool answers");
        assert!(is_alone, "a transaction is still open");
        let mut outside = PgConnection::connect(&self.database.url)
            .await
            .expect("connect");
        sqlx::raw_sql(FRESH_TABLE)
            .execute(&mut outside)
            .await
            .expect("a table");
        sqlx::query("INSERT INTO written VALUES (1)")
            .execute(&self.cloud.db)
            .await
            .expect("a write");
        let is_committed = async {
            while !sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT one FROM written)")
                .fetch_one(&mut outside)
                .await
                .expect("an answer")
            {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        let in_time = tokio::time::timeout(Duration::from_secs(20), is_committed).await;
        assert!(in_time.is_ok(), "the write is not committed");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_caller_that_leaves_while_begin_is_on_the_wire_leaves_nothing_open() {
    let single = single().await;

    let work = async {
        let _ = single.cloud.db.begin().await;
    };
    single.leaves_during("BEGIN", work).await;

    single.assert_none_waits_in_a_transaction().await;
    single.assert_clean().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_caller_that_leaves_while_commit_or_rollback_is_on_the_wire_leaves_nothing_open() {
    let single = single().await;

    let commit = single.cloud.db.begin().await.expect("begin");
    let work = async {
        let _ = commit.commit().await;
    };
    single.leaves_during("COMMIT", work).await;
    single.assert_clean().await;
    let rollback = single.cloud.db.begin().await.expect("begin");
    let work = async {
        let _ = rollback.rollback().await;
    };
    single.leaves_during("ROLLBACK", work).await;

    single.assert_clean().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_left_in_a_failed_transaction_is_not_handed_out() {
    let single = single().await;
    let mut connection = single.cloud.db.acquire().await.expect("a connection");
    sqlx::raw_sql("BEGIN")
        .execute(&mut *connection)
        .await
        .expect("begin");
    let failed = sqlx::raw_sql("SELECT 1 / 0")
        .execute(&mut *connection)
        .await;
    assert!(failed.is_err());

    drop(connection);

    single.assert_none_waits_in_a_transaction().await;
    single.assert_clean().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_healthy_open_transaction_given_back_is_ended_before_anyone_asks_again() {
    let single = single().await;
    let mut connection = single.cloud.db.acquire().await.expect("a connection");
    sqlx::raw_sql("BEGIN")
        .execute(&mut *connection)
        .await
        .expect("begin");

    drop(connection);

    single.assert_none_waits_in_a_transaction().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_without_a_transaction_is_kept() {
    let single = single().await;
    let mut backends = Vec::new();

    for _ in 0..5 {
        let backend: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&single.cloud.db)
            .await
            .expect("the pool answers");
        backends.push(backend);
        let transaction = single.cloud.db.begin().await.expect("begin");
        transaction.commit().await.expect("commit");
    }

    assert_eq!(backends, vec![backends[0]; 5]);
}
