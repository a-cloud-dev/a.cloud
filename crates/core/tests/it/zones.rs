use std::time::Duration;

use sqlx::PgPool;

use crate::common::world;

const IN_TIME: Duration = Duration::from_secs(60);
const WAITS: &str = "SELECT EXISTS (SELECT 1 FROM pg_locks
    WHERE NOT granted AND relation = 'exposure_policies'::regclass)";

async fn until_a_reader_waits(db: &PgPool) {
    loop {
        let waits: bool = sqlx::query_scalar(WAITS).fetch_one(db).await.unwrap();
        if waits {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[sqlx::test]
async fn zones_loaded_before_a_change_are_not_kept_after_it(db: PgPool) {
    let cloud = world(db.clone()).cloud;
    let rights = cloud.plugins.rights();
    let leased = async {
        while rights.leased_revision().is_none() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(IN_TIME, leased).await.unwrap();
    let access = cloud.access.clone();
    let mut holding = db.begin().await.unwrap();
    sqlx::query("LOCK TABLE exposure_policies")
        .execute(&mut *holding)
        .await
        .unwrap();
    let reader = access.clone();
    let reading = tokio::spawn(async move { reader.snapshot().await });
    let waiting = until_a_reader_waits(&db);
    tokio::time::timeout(IN_TIME, waiting).await.unwrap();

    sqlx::query("UPDATE network_zones SET label = 'Changed'")
        .execute(&db)
        .await
        .unwrap();
    access.invalidate();
    holding.commit().await.unwrap();
    reading.await.unwrap().unwrap();

    let zones = &access.snapshot().await.unwrap().zones;
    assert!(!zones.is_empty());
    assert!(zones.iter().all(|zone| zone.label == "Changed"));
}
