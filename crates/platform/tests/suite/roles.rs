use acloud_core::testing::TestDatabase;
use acloud_core::testing::plugin_store as store;
use sqlx::{Connection, PgConnection};

use crate::harness::database_url;

pub struct DropRoles {
    pub database: Option<TestDatabase>,
    pub url: String,
}

impl Drop for DropRoles {
    fn drop(&mut self) {
        let (url, database) = (self.url.clone(), self.database.take());
        let work = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let roles = runtime.block_on(async {
                let mut connection = PgConnection::connect(&url).await.unwrap();
                store::plugin_roles(&mut connection)
                    .await
                    .unwrap_or_default()
            });
            drop(database);
            runtime.block_on(async {
                let mut admin = PgConnection::connect(&database_url()).await.unwrap();
                store::drop_roles(&mut admin, &roles).await;
            });
        });
        let _ = work.join();
    }
}
