use std::path::Path;
use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::mail::MailListener;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

const PATIENCE: Duration = Duration::from_secs(3);
const HEARD_WITHIN: Duration = Duration::from_millis(500);
const ROUNDS: usize = 20;

async fn single_connection(db: &PgPool) -> PgPool {
    PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(PATIENCE)
        .connect_with(db.connect_options().as_ref().clone())
        .await
        .unwrap()
}

fn node(db: PgPool, data: &Path) -> Cloud {
    Cloud::with_pool(db, data).unwrap()
}

#[sqlx::test]
async fn a_node_that_listens_leaves_every_pool_connection_to_its_queries(db: PgPool) {
    let queries = single_connection(&db).await;
    let data = tempfile::tempdir().unwrap();
    let cloud = node(queries.clone(), data.path());
    let _chat = cloud.chat.listen().await.unwrap();
    let _mail = MailListener::connect(&queries).await.unwrap();
    let _rights = cloud.plugins.rights();
    tokio::time::sleep(HEARD_WITHIN).await;

    for _ in 0..ROUNDS {
        cloud.settings.get("instance.name").await.unwrap();
    }
}

#[sqlx::test]
async fn closing_the_pool_ends_a_listener(db: PgPool) {
    let queries = single_connection(&db).await;
    let mut mail = MailListener::connect(&queries).await.unwrap();

    let ended = async { tokio::join!(mail.recv(), queries.close()).0.is_err() };

    assert!(tokio::time::timeout(PATIENCE, ended).await.unwrap());
}
