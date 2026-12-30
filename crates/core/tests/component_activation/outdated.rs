use acloud_apps::{
    ArtifactRef, ComponentArtifact, ComponentError, ComponentStaging, Cutover, Expected, To,
    remove_outdated, require_stored,
};
use acloud_core::iam::By;
use acloud_core::testing::aging::age_versions;
use acloud_core::testing::committed;
use serde_json::json;
use sqlx::PgPool;

use crate::rollback::roll_back;
use crate::support::{SCOPE, TestResult, World, authority_of, spec, world};

const APP: &str = "spare";

async fn stage(world: &World, version: &'static str) -> TestResult<ArtifactRef> {
    let spare = spec(APP).version(version).brings("version.txt", version);
    world.stage(spare).await
}

async fn went_live(world: &World, versions: &[&'static str]) -> TestResult<Vec<ArtifactRef>> {
    let mut live = Vec::new();
    for version in versions {
        let staged = stage(world, version).await?;
        world.activate(&[&staged]).await?;
        live.push(staged);
    }
    Ok(live)
}

async fn clean_up(world: &World) -> TestResult<usize> {
    Ok(remove_outdated(&world.cloud.base, &By::System("test")).await?)
}

async fn stored(world: &World) -> TestResult<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT version FROM plugin_component_artifacts WHERE plugin_id = $1 ORDER BY version",
    )
    .bind(APP)
    .fetch_all(&world.db)
    .await?)
}

async fn files_of(world: &World) -> TestResult<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT a.version FROM plugin_component_files f
         JOIN plugin_component_artifacts a USING (plugin_id, digest)
         WHERE a.plugin_id = $1 ORDER BY 1",
    )
    .bind(APP)
    .fetch_all(&world.db)
    .await?)
}

#[sqlx::test]
async fn the_live_version_and_the_one_before_stay_and_the_rest_goes_after_a_day(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    went_live(&world, &["1.0.0", "1.1.0", "1.2.0"]).await?;
    assert_eq!(clean_up(&world).await?, 0);
    age_versions(&world.db).await?;

    assert_eq!(clean_up(&world).await?, 1);

    assert_eq!(stored(&world).await?, ["1.1.0", "1.2.0"]);
    assert_eq!(files_of(&world).await?, ["1.1.0", "1.2.0"]);
    let given_back: Vec<String> = sqlx::query_scalar("SELECT blob FROM dead_blobs")
        .fetch_all(&world.db)
        .await?;
    for content in ["spare@1.0.0", "1.0.0"] {
        let blob = blake3::hash(content.as_bytes()).to_hex().to_string();
        assert!(given_back.contains(&blob), "{content}");
    }
    assert_eq!(world.audited("component.remove_version").await?, 1);
    assert_eq!(clean_up(&world).await?, 0);
    assert!(matches!(
        roll_back(&world, 1).await,
        Err(ComponentError::UnknownGeneration { generation: 1 })
    ));
    roll_back(&world, 2).await?;
    Ok(())
}

#[sqlx::test]
async fn an_app_that_is_switched_off_keeps_its_last_version_and_the_one_before(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    went_live(&world, &["1.0.0", "1.1.0", "1.2.0"]).await?;
    world.turn(APP, false).await?;
    age_versions(&world.db).await?;
    clean_up(&world).await?;
    assert_eq!(stored(&world).await?, ["1.1.0", "1.2.0"]);

    world.activate(&[]).await?;
    age_versions(&world.db).await?;
    clean_up(&world).await?;
    assert_eq!(stored(&world).await?, ["1.1.0", "1.2.0"]);
    Ok(())
}

#[sqlx::test]
async fn a_version_taken_back_at_once_does_not_push_out_the_good_one(db: PgPool) -> TestResult {
    let world = world(db)?;
    let live = went_live(&world, &["1.0.0", "1.1.0", "1.2.0"]).await?;
    world.activate(&[&live[1]]).await?;
    age_versions(&world.db).await?;

    clean_up(&world).await?;

    assert_eq!(stored(&world).await?, ["1.0.0", "1.1.0"]);

    let next = went_live(&world, &["1.3.0"]).await?;
    world.activate(&[&next[0]]).await?;
    age_versions(&world.db).await?;
    clean_up(&world).await?;
    assert_eq!(stored(&world).await?, ["1.1.0", "1.3.0"]);
    Ok(())
}

#[sqlx::test]
async fn a_version_that_waits_stays_however_old_it_is(db: PgPool) -> TestResult {
    let world = world(db)?;
    let live = went_live(&world, &["1.0.0", "1.1.0", "1.2.0"]).await?;
    let waiting = stage(&world, "2.0.0").await?;
    world.activate(&[&live[2]]).await?;
    age_versions(&world.db).await?;

    clean_up(&world).await?;

    assert_eq!(stored(&world).await?, ["1.1.0", "1.2.0", "2.0.0"]);
    world.activate(&[&waiting]).await?;
    Ok(())
}

async fn admit(
    world: &World,
    version: &str,
    content: &str,
) -> TestResult<Result<(), ComponentError>> {
    let digest = blake3::hash(content.as_bytes()).to_hex().to_string();
    let blob = world.store(content.into()).await?;
    let staging = ComponentStaging {
        artifact: ComponentArtifact {
            plugin_id: APP,
            version,
            digest: &digest,
            blob_hash: &blob,
            authority: &authority_of(APP),
        },
        manifest: &json!({}),
        imports: &[],
        exports: &[],
        migrations: &[],
        files: &[],
        registry_id: None,
    };
    let by = By::System("test");
    if let Err(refused) = acloud_apps::preview(&world.cloud.base, SCOPE, &staging, &by).await {
        return Ok(Err(refused));
    }
    Ok(world.admit(&staging).await)
}

#[sqlx::test]
async fn a_removed_version_is_still_known_by_its_number_and_content(db: PgPool) -> TestResult {
    let world = world(db)?;
    went_live(&world, &["1.0.0", "1.1.0", "1.2.0"]).await?;
    age_versions(&world.db).await?;
    clean_up(&world).await?;

    assert!(matches!(
        admit(&world, "1.0.0", "another content").await?,
        Err(ComponentError::AdmissionRefused)
    ));
    assert_eq!(stored(&world).await?, ["1.1.0", "1.2.0"]);
    admit(&world, "1.0.0", "spare@1.0.0").await??;
    assert_eq!(stored(&world).await?, ["1.0.0", "1.1.0", "1.2.0"]);
    assert_eq!(clean_up(&world).await?, 0);
    Ok(())
}

#[sqlx::test]
async fn going_back_to_a_version_that_just_went_away_is_refused(db: PgPool) -> TestResult {
    let world = world(db)?;
    let live = went_live(&world, &["1.0.0", "1.1.0", "1.2.0"]).await?;
    age_versions(&world.db).await?;
    clean_up(&world).await?;

    let known = async |wanted: &ArtifactRef| {
        committed(&world.cloud, async |tx| {
            require_stored(tx, SCOPE, wanted, &By::System("test")).await
        })
        .await
    };
    assert!(matches!(
        known(&live[0]).await,
        Err(ComponentError::UnknownArtifact { .. })
    ));
    known(&live[1]).await?;
    Ok(())
}

#[sqlx::test]
async fn an_activation_that_meets_the_clean_up_gets_a_whole_version_or_none(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    let live = went_live(&world, &["1.0.0", "1.1.0", "1.2.0"]).await?;
    for round in 0..12 {
        world.activate(&[&live[1]]).await?;
        world.activate(&[&live[2]]).await?;
        stage(&world, "1.0.0").await.ok();
        age_versions(&world.db).await?;
        let to = To::Releases(&live[..1]);
        let activate = async {
            if round % 2 == 0 {
                tokio::task::yield_now().await;
            }
            world
                .switch(SCOPE, to, Expected::Current, Cutover::Drain)
                .await
        };

        let (activated, removed) = tokio::join!(activate, clean_up(&world));

        removed?;
        let has_it = stored(&world).await?.contains(&"1.0.0".to_owned());
        match activated {
            Ok(_) => assert!(has_it, "round {round}"),
            Err(ComponentError::UnknownArtifact { .. }) => assert!(!has_it, "round {round}"),
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

#[sqlx::test]
async fn a_server_that_is_updated_knows_what_its_versions_were(db: PgPool) -> TestResult {
    let world = world(db)?;
    let live = went_live(&world, &["1.9.0", "1.10.0", "1.11.0"]).await?;
    stage(&world, "2.0.0").await?;
    stage(&world, "1.2.0").await?;
    world.activate(&[&live[2]]).await?;
    sqlx::query("DELETE FROM plugin_component_versions")
        .execute(&world.db)
        .await?;
    let migration = include_str!("../../migrations/1502_versions_of_apps.sql");
    let filled = &migration[migration.rfind("WITH stretches").ok_or("no data")?..];
    sqlx::query(filled).execute(&world.db).await?;
    age_versions(&world.db).await?;

    clean_up(&world).await?;

    assert_eq!(stored(&world).await?, ["1.10.0", "1.11.0", "2.0.0"]);
    Ok(())
}
