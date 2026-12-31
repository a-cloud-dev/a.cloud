use acloud_apps::index_age::{list_dates, tell_future_date, tell_silence};
use acloud_apps::registries::{add, keep_index};
use acloud_apps::{ComponentError, IndexFault, PluginRegistry};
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
    assert_eq!(accepted(&world).await?, Some(IN_2099));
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

async fn told(world: &World, kind: &str) -> TestResult<i64> {
    let told = "SELECT count(*) FROM suite_notifications WHERE kind = $1";
    let told = sqlx::query_scalar(told).bind(kind);
    Ok(told.fetch_one(&world.db).await?)
}

#[sqlx::test]
async fn a_source_that_moved_and_was_never_read_is_silent_from_the_move(db: PgPool) -> TestResult {
    let world = with_source(db).await?;
    administrator(&world, "root").await?;
    let by = By::System("test");
    read(&world, None).await?;
    sqlx::query("UPDATE plugin_registries SET synced_at = 0, silence_told_at = 1, placed_at = 0")
        .execute(&world.db)
        .await?;
    let moved = PluginRegistry {
        url: "https://moved.example/index.json".to_owned(),
        ..source()
    };
    committed(&world.cloud, async |tx| add(tx, &moved, &by).await).await?;

    for (days, expected) in [(0, 0), (6, 0), (2, 1), (1, 1)] {
        sqlx::query("UPDATE plugin_registries SET placed_at = placed_at - $1")
            .bind(days * DAY)
            .execute(&world.db)
            .await?;
        committed(&world.cloud, async |tx| tell_silence(tx, &moved, &by).await).await?;
        assert_eq!(told(&world, "registry_silent").await?, expected);
    }
    Ok(())
}

#[sqlx::test]
async fn a_kept_date_in_the_future_is_told_to_the_administrators_once(db: PgPool) -> TestResult {
    let world = with_source(db).await?;
    administrator(&world, "root").await?;
    let by = By::System("test");
    let now = unix_now();
    for (kept, left, expected) in [
        (now + DAY / 2, Some(now + DAY / 2), 0),
        (IN_2099, Some(IN_2099), 1),
        (now, Some(now), 1),
    ] {
        sqlx::query("UPDATE plugin_registries SET index_made_at = $1")
            .bind(kept)
            .execute(&world.db)
            .await?;
        for _ in 0..2 {
            committed(&world.cloud, async |tx| {
                tell_future_date(tx, &source(), &by).await
            })
            .await?;
        }
        assert_eq!(accepted(&world).await?, left);
        assert_eq!(told(&world, "registry_date").await?, expected);
    }
    Ok(())
}

#[sqlx::test]
async fn a_list_is_old_after_thirty_days(db: PgPool) -> TestResult {
    let world = with_source(db).await?;
    assert!(
        list_dates(&mut *world.cloud.connection().await?)
            .await?
            .is_empty()
    );
    for (days, is_old) in [(31, true), (29, false)] {
        let made_at = unix_now() - days * DAY;
        read(&world, Some(made_at)).await?;
        let dates = list_dates(&mut *world.cloud.connection().await?).await?;
        assert_eq!(
            (dates["source"].made_at, dates["source"].is_old),
            (made_at, is_old)
        );
    }
    Ok(())
}

#[sqlx::test]
async fn a_kept_date_ahead_of_the_clock_outlives_every_older_list(db: PgPool) -> TestResult {
    let world = with_source(db).await?;
    administrator(&world, "root").await?;
    let by = By::System("test");
    let accepted_before = unix_now() + 3 * DAY;
    sqlx::query("UPDATE plugin_registries SET index_made_at = $1 WHERE id = 'source'")
        .bind(accepted_before)
        .execute(&world.db)
        .await?;

    for made_at in [Some(unix_now()), None] {
        read(&world, made_at).await?;
        assert_eq!(accepted(&world).await?, Some(accepted_before));
        let telling = committed(&world.cloud, async |tx| {
            tell_future_date(tx, &source(), &by).await
        });
        telling.await?;
    }
    assert_eq!(told(&world, "registry_date").await?, 1);

    sqlx::query("UPDATE plugin_registries SET index_made_at = index_made_at - $1")
        .bind(3 * DAY)
        .execute(&world.db)
        .await?;
    let older = read(&world, Some(accepted_before - 4 * DAY)).await;
    assert_eq!(fault(older), Some(IndexFault::Older));
    Ok(())
}
