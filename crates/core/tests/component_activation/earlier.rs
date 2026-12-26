use acloud_core::iam::By;
use acloud_core::plugins::{ArtifactRef, EARLIER_EDITION_SECONDS, EARLIER_EDITIONS, Plugins};
use sqlx::PgPool;

use crate::rollback::roll_back;
use crate::support::{SCOPE, TestResult, World, authority_of, spec, world};

const APP: &str = "app";
const VERSIONS: [&str; 8] = [
    "1.0.0", "1.1.0", "1.2.0", "1.3.0", "1.4.0", "1.5.0", "1.6.0", "1.7.0",
];

async fn edition(world: &World, version: &'static str) -> TestResult<ArtifactRef> {
    let staged = world.stage(spec(APP).version(version)).await?;
    sqlx::query(
        "INSERT INTO plugin_component_pages
         (plugin_id, digest, manifest_json, bundle, bundle_digest, assets_digest)
         VALUES ($1, $2, '{}', $3, $2, $2) ON CONFLICT DO NOTHING",
    )
    .bind(APP)
    .bind(&staged.digest)
    .bind(version.as_bytes())
    .execute(&world.db)
    .await?;
    Ok(staged)
}

async fn updated(world: &World, versions: &[&'static str]) -> TestResult<Vec<ArtifactRef>> {
    let mut editions = Vec::new();
    for version in versions {
        let staged = edition(world, version).await?;
        world.activate(&[&staged]).await?;
        editions.push(staged);
    }
    Ok(editions)
}

async fn is_reachable(plugins: &Plugins, edition: &ArtifactRef) -> TestResult<bool> {
    let found = plugins
        .assets
        .earlier_bundle(SCOPE, APP, &edition.digest)
        .await?;
    Ok(found.is_some())
}

async fn reachable(world: &World, editions: &[ArtifactRef]) -> TestResult<Vec<bool>> {
    let mut answers = Vec::new();
    for edition in editions {
        answers.push(is_reachable(&world.plugins, edition).await?);
    }
    Ok(answers)
}

async fn replaced_earlier(world: &World, edition: &ArtifactRef, seconds: i64) -> TestResult {
    sqlx::query(
        "UPDATE plugin_component_earlier_editions SET replaced_at = replaced_at - $2
         WHERE digest = $1",
    )
    .bind(&edition.digest)
    .bind(seconds)
    .execute(&world.db)
    .await?;
    Ok(())
}

#[sqlx::test]
async fn after_two_updates_the_edition_two_back_is_still_reachable(db: PgPool) -> TestResult {
    let world = world(db)?;
    let editions = updated(&world, &VERSIONS[..3]).await?;
    assert_eq!(reachable(&world, &editions).await?, [true, true, false]);
    Ok(())
}

#[sqlx::test]
async fn an_edition_is_reachable_for_a_fixed_time_after_it_was_replaced(db: PgPool) -> TestResult {
    let world = world(db)?;
    let editions = updated(&world, &VERSIONS[..3]).await?;
    replaced_earlier(&world, &editions[0], EARLIER_EDITION_SECONDS).await?;
    replaced_earlier(&world, &editions[1], EARLIER_EDITION_SECONDS - 60).await?;
    assert_eq!(reachable(&world, &editions).await?, [false, true, false]);
    Ok(())
}

#[sqlx::test]
async fn at_most_a_fixed_number_of_earlier_editions_is_reachable(db: PgPool) -> TestResult {
    let world = world(db)?;
    let editions = updated(&world, &VERSIONS).await?;
    let answers = reachable(&world, &editions).await?;
    let first = VERSIONS.len() - 1 - usize::try_from(EARLIER_EDITIONS)?;
    let expected: Vec<bool> = (0..VERSIONS.len())
        .map(|at| at >= first && at < VERSIONS.len() - 1)
        .collect();
    assert_eq!(answers, expected);
    Ok(())
}

#[sqlx::test]
async fn updates_of_other_apps_do_not_take_an_edition_away(db: PgPool) -> TestResult {
    let world = world(db)?;
    let editions = updated(&world, &VERSIONS[..2]).await?;
    for version in VERSIONS {
        let other = world.stage(spec("other").version(version)).await?;
        world.activate(&[&editions[1], &other]).await?;
    }
    assert_eq!(reachable(&world, &editions).await?, [true, false]);
    Ok(())
}

#[sqlx::test]
async fn a_rollback_ends_every_earlier_edition_at_once(db: PgPool) -> TestResult {
    let world = world(db)?;
    let editions = updated(&world, &VERSIONS[..3]).await?;
    roll_back(&world, 2).await?;
    assert_eq!(reachable(&world, &editions).await?, [false; 3]);
    Ok(())
}

#[sqlx::test]
async fn going_back_to_a_lower_version_counts_as_a_rollback(db: PgPool) -> TestResult {
    let world = world(db)?;
    let editions = updated(&world, &VERSIONS[..3]).await?;
    world.activate(&[&editions[0]]).await?;
    assert_eq!(reachable(&world, &editions).await?, [false; 3]);
    Ok(())
}

#[sqlx::test]
async fn switching_an_app_off_ends_its_earlier_editions_for_good(db: PgPool) -> TestResult {
    let world = world(db)?;
    let editions = updated(&world, &VERSIONS[..2]).await?;
    world
        .plugins
        .installer
        .want(APP, false, &By::System("test"))
        .await?;
    assert_eq!(reachable(&world, &editions).await?, [false; 2]);
    world
        .plugins
        .installer
        .turn_on(APP, &By::System("test"))
        .await?;
    assert_eq!(reachable(&world, &editions).await?, [false; 2]);
    Ok(())
}

#[sqlx::test]
async fn an_app_whose_maker_is_no_longer_trusted_has_no_earlier_editions(db: PgPool) -> TestResult {
    let world = world(db)?;
    let editions = updated(&world, &VERSIONS[..2]).await?;
    for trusted in [false, true] {
        world
            .plugins
            .installer
            .trust_authority(&authority_of(APP), trusted, &By::System("test"))
            .await?;
        assert_eq!(reachable(&world, &editions).await?, [false; 2]);
    }
    Ok(())
}

#[sqlx::test]
async fn an_app_that_left_has_no_earlier_editions(db: PgPool) -> TestResult {
    let world = world(db)?;
    let editions = updated(&world, &VERSIONS[..2]).await?;
    world.activate(&[]).await?;
    assert_eq!(reachable(&world, &editions).await?, [false; 2]);
    world
        .plugins
        .installer
        .want(APP, false, &By::System("test"))
        .await?;
    world
        .plugins
        .installer
        .uninstall(APP, &By::System("test"))
        .await?;
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM plugin_component_earlier_editions")
        .fetch_one(&world.db)
        .await?;
    assert_eq!(kept, 0);
    Ok(())
}
