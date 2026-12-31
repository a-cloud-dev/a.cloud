use acloud_apps::index_age::tell_silence;
use acloud_apps::registries::{add, keep_index};
use acloud_apps::{ComponentError, IndexFault};
use acloud_base::secret::unix_now;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use sqlx::PgPool;

use crate::samples::{index, source};
use crate::support::{TestResult, World, world};
use crate::who_may::administrator;

const DAY: i64 = 86_400;
const IN_2099: i64 = 4_070_908_800;

async fn with_source(db: PgPool) -> TestResult<World> {
    let world = world(db)?;
    let by = By::System("test");
    committed(&world.cloud, async |tx| add(tx, &source(), &by).await).await?;
    Ok(world)
}

async fn read(world: &World, made_at: Option<i64>) -> Result<(), ComponentError> {
    let by = By::System("test");
    committed(&world.cloud, async |tx| {
        keep_index(tx, &source(), &index(made_at, &[]), &by).await
    })
    .await
}

async fn accepted(world: &World) -> TestResult<Option<i64>> {
    let kept =
        sqlx::query_scalar("SELECT index_made_at FROM plugin_registries WHERE id = 'source'");
    Ok(kept.fetch_one(&world.db).await?)
}

fn fault(outcome: Result<(), ComponentError>) -> Option<IndexFault> {
    match outcome {
        Err(ComponentError::Index(fault)) => Some(fault),
        _ => None,
    }
}

#[sqlx::test]
async fn an_older_list_is_refused_and_changes_nothing(db: PgPool) -> TestResult {
    let world = with_source(db).await?;
    let now = unix_now();
    read(&world, None).await?;
    read(&world, Some(now)).await?;
    read(&world, Some(now)).await?;

    assert_eq!(
        fault(read(&world, Some(now - 1)).await),
        Some(IndexFault::Older)
    );
    assert_eq!(fault(read(&world, None).await), Some(IndexFault::Undated));

    assert_eq!(accepted(&world).await?, Some(now));
    Ok(())
}

#[sqlx::test]
async fn a_list_from_the_future_blocks_no_registry(db: PgPool) -> TestResult {
    let world = with_source(db).await?;

    assert_eq!(
        fault(read(&world, Some(IN_2099)).await),
        Some(IndexFault::Future)
    );
    assert_eq!(accepted(&world).await?, None);

    sqlx::query("UPDATE plugin_registries SET index_made_at = $1")
        .bind(IN_2099)
        .execute(&world.db)
        .await?;
    read(&world, Some(unix_now())).await?;
    assert!(accepted(&world).await? < Some(IN_2099));
    Ok(())
}

#[sqlx::test]
async fn two_servers_that_read_at_once_keep_the_newer_list(db: PgPool) -> TestResult {
    let world = with_source(db).await?;
    for round in 0..10 {
        let newer = unix_now() - DAY + round * 2;

        let (one, two) = tokio::join!(read(&world, Some(newer - 1)), read(&world, Some(newer)));

        two?;
        assert!(one.is_ok() || fault(one) == Some(IndexFault::Older));
        assert_eq!(accepted(&world).await?, Some(newer));
    }
    Ok(())
}

#[sqlx::test]
async fn administrators_are_told_once_that_a_registry_stays_silent(db: PgPool) -> TestResult {
    let world = with_source(db).await?;
    administrator(&world, "root").await?;
    read(&world, None).await?;
    let silent = async |days: i64| -> TestResult<i64> {
        sqlx::query("UPDATE plugin_registries SET synced_at = $1")
            .bind(unix_now() - days * DAY)
            .execute(&world.db)
            .await?;
        let by = By::System("test");
        committed(&world.cloud, async |tx| {
            tell_silence(tx, &source(), &by).await
        })
        .await?;
        let told = "SELECT count(*) FROM suite_notifications WHERE kind = 'registry_silent'";
        Ok(sqlx::query_scalar(told).fetch_one(&world.db).await?)
    };

    assert_eq!(silent(6).await?, 0);
    assert_eq!(silent(8).await?, 1);
    assert_eq!(silent(9).await?, 1);
    read(&world, None).await?;
    assert_eq!(silent(8).await?, 2);
    Ok(())
}
