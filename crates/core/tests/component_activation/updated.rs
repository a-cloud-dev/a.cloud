use acloud_apps::ArtifactRef;
use acloud_core::testing::aging::age_versions;
use sqlx::PgPool;

use crate::outdated::{clean_up, stage, stored, went_live};
use crate::support::{TestResult, World, spec, world};

const MIGRATION: &str = include_str!("../../migrations/1502_versions_of_apps.sql");
const CAME_AFTER: &str = "SELECT o.version FROM plugin_component_versions v
    LEFT JOIN plugin_component_versions o ON (o.plugin_id, o.digest) = (v.plugin_id, v.came_after)
    WHERE v.was_live AND v.plugin_id = 'spare'";

async fn updated(world: &World) -> TestResult {
    sqlx::query("DELETE FROM plugin_component_versions")
        .execute(&world.db)
        .await?;
    let filled = &MIGRATION[MIGRATION.find("WITH ").ok_or("no data")?..];
    sqlx::query(filled).execute(&world.db).await?;
    age_versions(&world.db).await?;
    Ok(())
}

async fn others_switched(world: &World, live: &ArtifactRef, times: usize) -> TestResult {
    let mut others = Vec::new();
    for version in ["1.0.0", "2.0.0"] {
        others.push(world.stage(spec("other").version(version)).await?);
    }
    for other in others.iter().cycle().take(times) {
        world.activate(&[live, other]).await?;
    }
    Ok(())
}

#[sqlx::test]
async fn an_update_never_takes_the_last_good_version_for_the_bad_one(db: PgPool) -> TestResult {
    let world = world(db)?;
    let live = went_live(&world, &["1.0.0", "1.1.0"]).await?;
    world.activate(&[&live[0]]).await?;
    let now = went_live(&world, &["1.2.0"]).await?;
    others_switched(&world, &now[0], 5).await?;

    updated(&world).await?;

    clean_up(&world).await?;
    assert_eq!(stored(&world).await?, ["1.0.0", "1.1.0", "1.2.0"]);
    let before: Vec<Option<String>> = sqlx::query_scalar(CAME_AFTER).fetch_all(&world.db).await?;
    assert_eq!(before, [None], "nothing is left that says what was before");
    Ok(())
}

#[sqlx::test]
async fn an_update_after_a_way_back_keeps_every_version(db: PgPool) -> TestResult {
    let world = world(db)?;
    let live = went_live(&world, &["1.0.0", "1.1.0", "1.2.0"]).await?;
    world.activate(&[&live[1]]).await?;
    others_switched(&world, &live[1], 4).await?;

    updated(&world).await?;

    clean_up(&world).await?;
    assert_eq!(stored(&world).await?, ["1.0.0", "1.1.0", "1.2.0"]);
    let before: Vec<Option<String>> = sqlx::query_scalar(CAME_AFTER).fetch_all(&world.db).await?;
    assert_eq!(before, [Some("1.2.0".to_owned())]);
    Ok(())
}

#[sqlx::test]
async fn only_what_goes_live_after_the_update_is_cleaned_up_later(db: PgPool) -> TestResult {
    let world = world(db)?;
    let live = went_live(&world, &["1.0.0", "1.1.0", "1.2.0"]).await?;
    stage(&world, "0.9.0").await?;
    updated(&world).await?;

    went_live(&world, &["2.0.0", "2.1.0"]).await?;
    age_versions(&world.db).await?;
    assert_eq!(clean_up(&world).await?, 1, "1.2.0 was live at the update");
    assert_eq!(
        stored(&world).await?,
        ["0.9.0", "1.0.0", "1.1.0", "2.0.0", "2.1.0"]
    );

    world.activate(&[&live[0]]).await?;
    went_live(&world, &["3.0.0", "3.1.0"]).await?;
    age_versions(&world.db).await?;
    clean_up(&world).await?;
    assert_eq!(
        stored(&world).await?,
        ["0.9.0", "1.1.0", "3.0.0", "3.1.0"],
        "1.0.0 went live again and counts from then on"
    );
    Ok(())
}
