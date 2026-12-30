use acloud_apps::KEPT_EARLIER_GENERATIONS;
use sqlx::PgPool;

use crate::support::{STORE, TestResult, World, chain, spec, world};

async fn sweep(world: &World) -> TestResult<()> {
    sqlx::query("UPDATE dead_blobs SET dead_since = 0")
        .execute(&world.db)
        .await?;
    for name in pending_blobs(world).await? {
        let file = std::fs::File::options()
            .write(true)
            .open(world.cloud.blobs.local(&name).await?)?;
        file.set_modified(std::time::UNIX_EPOCH)?;
    }
    world.cloud.blobs.sweep().await?;
    Ok(())
}

async fn pending_blobs(world: &World) -> TestResult<Vec<String>> {
    let pending: Vec<String> = sqlx::query_scalar("SELECT blob FROM dead_blobs")
        .fetch_all(&world.db)
        .await?;
    Ok(pending)
}

#[sqlx::test]
async fn blobs_of_retained_generations_survive_the_sweep(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    let used = world.live_blob(1, "base").await?.ok_or("base missing")?;
    let unused = world.stage(spec("spare")).await?;
    let spare = blake3::hash(b"spare@1.0.0").to_hex().to_string();
    assert!(world.uninstall("base").await.is_err());
    world.turn(&unused.plugin, false).await?;
    world.uninstall(&unused.plugin).await?;
    sweep(&world).await?;
    assert!(world.cloud.blobs.local(&used).await.is_ok());
    assert!(world.cloud.blobs.local(&spare).await.is_err());
    Ok(())
}

#[sqlx::test]
async fn pruning_keeps_the_active_generation_and_a_fixed_number_before_it(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    let total = i64::try_from(KEPT_EARLIER_GENERATIONS)? + 4;
    for _ in 0..total {
        world.activate(&chain.all()).await?;
    }
    let retained: Vec<i64> = sqlx::query_scalar(
        "SELECT generation FROM plugin_component_generations ORDER BY generation",
    )
    .fetch_all(&world.db)
    .await?;
    let first = total - i64::try_from(KEPT_EARLIER_GENERATIONS)?;
    assert_eq!(retained, (first..=total).collect::<Vec<_>>());
    assert_eq!(world.provider_of(first - 1, "middle", STORE).await?, None);
    assert!(world.provider_of(first, "middle", STORE).await?.is_some());
    Ok(())
}

#[sqlx::test]
async fn a_stored_generation_cannot_be_rewritten(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    for statement in [
        "UPDATE plugin_component_edges SET provider_export = 'x'",
        "UPDATE plugin_component_members SET position = 9",
        "UPDATE plugin_component_generations SET created_at = 0",
    ] {
        assert!(sqlx::query(statement).execute(&world.db).await.is_err());
    }
    Ok(())
}

#[sqlx::test]
async fn assets_leave_with_their_version_and_give_their_blobs_back(db: PgPool) -> TestResult {
    let world = world(db)?;
    let staged = world.stage(spec("spare")).await?;
    sqlx::query(
        "INSERT INTO plugin_component_assets
         (plugin_id, digest, variant, path, media_type, blob_hash, size, br_blob_hash, br_size)
         SELECT plugin_id, digest, 'sealed', 'engine.wasm', 'application/wasm', 'plain', 8, 'packed', 4
         FROM plugin_component_artifacts WHERE plugin_id = 'spare'",
    )
    .execute(&world.db)
    .await?;

    world.turn(&staged.plugin, false).await?;
    world.uninstall(&staged.plugin).await?;

    let released = pending_blobs(&world).await?;
    assert!(released.iter().any(|blob| blob == "plain"), "{released:?}");
    assert!(released.iter().any(|blob| blob == "packed"), "{released:?}");
    Ok(())
}

#[sqlx::test]
async fn a_file_of_a_package_stays_as_long_as_one_version_has_it(db: PgPool) -> TestResult {
    let world = world(db)?;
    let hash = |text: &str| blake3::hash(text.as_bytes()).to_hex().to_string();
    let (same, first, other) = (hash("same"), hash("one"), hash("same of another app"));
    let with = |version, words| {
        let spare = spec("spare").version(version);
        spare.brings("model.bin", "same").brings("words.txt", words)
    };
    world.stage(with("1.0.0", "one")).await?;
    world.stage(with("1.1.0", "two")).await?;
    let beside = spec("beside").brings("model.bin", "same of another app");
    world.stage(beside).await?;
    sweep(&world).await?;
    for blob in [&same, &first, &other] {
        assert!(world.cloud.blobs.local(blob).await.is_ok(), "{blob}");
    }

    sqlx::query(
        "DELETE FROM plugin_component_artifacts WHERE version = '1.0.0' AND plugin_id = 'spare'",
    )
    .execute(&world.db)
    .await?;
    sweep(&world).await?;
    assert!(world.cloud.blobs.local(&first).await.is_err());
    assert!(world.cloud.blobs.local(&same).await.is_ok());

    world.turn("spare", false).await?;
    world.uninstall("spare").await?;
    sweep(&world).await?;
    assert!(world.cloud.blobs.local(&same).await.is_err());
    assert!(world.cloud.blobs.local(&other).await.is_ok());
    Ok(())
}
