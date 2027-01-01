use std::collections::BTreeMap;

use acloud_apps::registries::{add, keep_index};
use acloud_apps::withdrawals::{Withdrawal, in_effect, overrule};
use acloud_apps::{ComponentError, IndexFault};
use acloud_base::secret::unix_now;
use acloud_core::backup::AppKey;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use sqlx::PgPool;

use crate::samples::{index, source};
use crate::support::{TestResult, World, empty_world, spec, world};
use crate::who_may::administrator;

const KEY: AppKey<'static> = AppKey {
    value: "base64:test-key-for-the-backup-tests",
    from_environment: true,
};
const HOUR: i64 = 3_600;

async fn read(world: &World, made_at: i64, withdrawn: &[Withdrawal]) -> Result<(), ComponentError> {
    let by = By::System("test");
    committed(&world.cloud, async |tx| {
        keep_index(tx, &source(), &index(Some(made_at), withdrawn), &by).await
    })
    .await
}

async fn with_source(world: &World) -> TestResult {
    let by = By::System("test");
    committed(&world.cloud, async |tx| add(tx, &source(), &by).await).await?;
    Ok(())
}

fn is_older(outcome: &Result<(), ComponentError>) -> bool {
    matches!(outcome, Err(ComponentError::Index(IndexFault::Older)))
}

async fn restored(from: &World, into: &World) -> TestResult {
    let backup = tempfile::tempdir()?;
    from.cloud.backups.create(backup.path(), KEY).await?;
    into.cloud.backups.restore(backup.path(), KEY).await?;
    Ok(())
}

#[sqlx::test]
async fn a_backup_brings_no_older_list_back_and_locks_no_registry_out(db: PgPool) -> TestResult {
    let old = world(db.clone())?;
    with_source(&old).await?;
    let backed_up = unix_now() - 10 * HOUR;
    read(&old, backed_up, &[]).await?;
    let now = empty_world(&db).await?;
    with_source(&now).await?;
    read(&now, backed_up + 5 * HOUR, &[]).await?;

    restored(&old, &now).await?;

    let (etag, said, is_due): (String, String, bool) = sqlx::query_as(
        "SELECT index_etag, sync_error, synced_at <= extract(epoch FROM now())::bigint - 3600
         FROM plugin_registries WHERE id = 'source'",
    )
    .fetch_one(&now.db)
    .await?;
    assert_eq!(
        (etag.as_str(), said.as_str(), is_due),
        ("", "registry_restored", true)
    );
    assert!(is_older(&read(&now, backed_up + HOUR, &[]).await));
    read(&now, backed_up + 5 * HOUR, &[]).await?;

    let fresh = empty_world(&db).await?;
    restored(&old, &fresh).await?;
    assert!(is_older(&read(&fresh, backed_up - 1, &[]).await));
    read(&fresh, backed_up + HOUR, &[]).await?;
    Ok(())
}

#[sqlx::test]
async fn a_backup_keeps_what_was_withdrawn_and_what_a_person_decided(db: PgPool) -> TestResult {
    let old = world(db.clone())?;
    with_source(&old).await?;
    let app = old.stage(spec("app")).await?;
    old.activate(&[&app]).await?;
    sqlx::query("UPDATE plugins SET source_registry_id = 'source' WHERE id = 'app'")
        .execute(&old.db)
        .await?;
    let root = administrator(&old, "root").await?;
    let stop = Withdrawal {
        app: "app".to_owned(),
        version: None,
        stops: true,
        reasons: BTreeMap::new(),
    };
    read(&old, unix_now(), &[stop]).await?;
    committed(&old.cloud, async |tx| {
        overrule(tx, ("app", "1.0.0"), &old.cloud.by(root)).await
    })
    .await?;

    let fresh = empty_world(&db).await?;
    restored(&old, &fresh).await?;

    let found = in_effect(&mut *fresh.cloud.connection().await?, "app").await?;
    let found = found.ok_or("the withdrawal")?;
    assert!(found.stops && found.is_overruled);
    Ok(())
}
