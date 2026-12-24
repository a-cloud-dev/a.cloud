use std::sync::Arc;
use std::time::Duration;

use acloud_core::capabilities::Invocation;
use acloud_core::capabilities::sql::{SqlHost, SqlLimits};
use acloud_core::testing::plugin_store::drop_roles;
use sqlx::{Connection, PgConnection, PgPool};

use crate::memory::{PlainVault, invocation, roles_of};

const MOST: usize = 2;
const LEAVING: usize = 1;

async fn open(db: &PgPool) -> usize {
    let found: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity a JOIN plugin_sql_logins l ON l.role_name = a.usename",
    )
    .fetch_one(db)
    .await
    .unwrap();
    usize::try_from(found).unwrap()
}

async fn write(host: SqlHost, tenant: usize) {
    let by = Invocation {
        tenant: format!("tenant{tenant}"),
        ..invocation()
    };
    let mut session = host.session(&by);
    session.begin().await.unwrap();
    session
        .query("INSERT INTO notes (title) VALUES ('kept')", &[])
        .await
        .unwrap();
    session.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn all_plugins_together_keep_only_so_many_connections_and_give_them_back() {
    let instance = crate::server_login::instance().await;
    let db = instance.cloud.db.clone();
    drop(crate::memory::host(&instance.cloud).await);
    let limits = SqlLimits {
        max_open: MOST,
        idle_timeout: Duration::from_secs(1),
        ..SqlLimits::default()
    };
    let host = SqlHost::new(&instance.cloud, Arc::new(PlainVault), limits);
    let writers: Vec<_> = (0..40)
        .map(|turn| tokio::spawn(write(host.clone(), turn % 8)))
        .collect();

    let mut most = 0;
    while !writers.iter().all(tokio::task::JoinHandle::is_finished) {
        most = most.max(open(&db).await);
    }

    for writer in writers {
        writer.await.unwrap();
    }
    assert!((1..=MOST + LEAVING).contains(&most), "{most}");
    tokio::time::timeout(Duration::from_secs(20), async {
        while open(&db).await > 0 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    let roles = roles_of(&db).await;
    drop(host);
    drop(instance);
    let base = std::env::var("DATABASE_URL").unwrap();
    drop_roles(&mut PgConnection::connect(&base).await.unwrap(), &roles).await;
}
