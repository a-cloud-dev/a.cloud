use acloud_core::iam::By;
use acloud_core::plugins::{ComponentArtifact, ComponentError, ComponentGrant, ComponentStaging};
use serde_json::json;
use sqlx::PgPool;

use crate::support::{SCOPE, TestResult, World, authority_of, spec, world};

const BLOBS: &str = "acloud:platform/config";
const ROUNDS: usize = 16;

async fn publish(
    world: &World,
    plugin: &str,
    version: &str,
    authority: &str,
) -> Result<bool, ComponentError> {
    let digest = blake3::hash(format!("{plugin}@{version}@{authority}").as_bytes()).to_hex();
    let manifest = json!({"capabilities": {"scopes": [BLOBS]}});
    world
        .plugins
        .installer
        .stage(
            &ComponentStaging {
                artifact: ComponentArtifact {
                    plugin_id: plugin,
                    version,
                    digest: digest.as_str(),
                    blob_hash: digest.as_str(),
                    authority,
                },
                manifest: &manifest,
                imports: &[],
                exports: &[],
                migrations: &[],
                registry_id: None,
            },
            &By::System("test"),
        )
        .await
}

async fn owners(world: &World, plugin: &str) -> TestResult<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT authority FROM plugin_component_artifacts WHERE plugin_id = $1",
    )
    .bind(plugin)
    .fetch_all(&world.db)
    .await?)
}

#[sqlx::test]
async fn another_trusted_authority_cannot_take_over_a_plugin_and_its_grants(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    let manifest = json!({"capabilities": {"scopes": [BLOBS]}});
    let app = world.stage(spec("app").manifest(manifest)).await?;
    let grant = ComponentGrant {
        scope: SCOPE,
        plugin: "app",
        capability: BLOBS,
        resource: None,
    };
    world
        .plugins
        .permissions
        .grant(&grant, &app.digest, &By::System("test"))
        .await?;
    world
        .plugins
        .installer
        .trust_authority("other", true, &By::System("test"))
        .await?;
    let takeover = publish(&world, "app", "2.0.0", "other").await;
    assert!(
        matches!(takeover, Err(ComponentError::ForeignPublisher { ref plugin }) if plugin == "app"),
        "{takeover:?}"
    );
    assert_eq!(owners(&world, "app").await?, [authority_of("app")]);
    assert!(publish(&world, "app", "2.0.0", &authority_of("app")).await?);
    Ok(())
}

#[sqlx::test]
async fn the_database_refuses_a_foreign_artifact_and_a_new_owner(db: PgPool) -> TestResult {
    let world = world(db)?;
    world.stage(spec("app")).await?;
    world
        .plugins
        .installer
        .trust_authority("other", true, &By::System("test"))
        .await?;
    let insert = sqlx::query(
        "INSERT INTO plugin_component_artifacts
         (plugin_id, digest, version, blob_hash, authority, manifest_json)
         VALUES ('app', repeat('a', 64), '2.0.0', repeat('b', 64), 'other', '{}')",
    )
    .execute(&world.db)
    .await;
    assert!(insert.is_err());
    let reassign = sqlx::query("UPDATE plugin_component_publishers SET authority = 'other'")
        .execute(&world.db)
        .await;
    assert!(
        reassign.is_err_and(|error| error.to_string().contains("immutable")),
        "the owner was rewritten"
    );
    Ok(())
}

#[sqlx::test]
async fn two_authorities_racing_for_a_new_plugin_leave_one_owner(db: PgPool) -> TestResult {
    let world = world(db)?;
    for authority in ["left", "right"] {
        world
            .plugins
            .installer
            .trust_authority(authority, true, &By::System("test"))
            .await?;
    }
    for round in 0..ROUNDS {
        let plugin = format!("plugin{round}");
        let (left, right) = tokio::join!(
            publish(&world, &plugin, "1.0.0", "left"),
            publish(&world, &plugin, "1.0.1", "right")
        );
        let winner = match (&left, &right) {
            (Ok(true), Err(ComponentError::ForeignPublisher { .. })) => "left",
            (Err(ComponentError::ForeignPublisher { .. }), Ok(true)) => "right",
            _ => return Err(format!("round {round}: {left:?} {right:?}").into()),
        };
        assert_eq!(owners(&world, &plugin).await?, [winner]);
    }
    Ok(())
}

#[sqlx::test]
async fn what_a_removed_app_left_behind_stays_with_its_publisher(db: PgPool) -> TestResult {
    let world = world(db)?;
    world.stage(spec("app")).await?;
    world
        .plugins
        .installer
        .trust_authority("other", true, &By::System("test"))
        .await?;
    world
        .plugins
        .installer
        .want("app", false, &By::System("test"))
        .await?;
    world
        .plugins
        .installer
        .uninstall("app", &By::System("test"))
        .await?;

    let stranger = publish(&world, "app", "2.0.0", "other").await;

    assert!(
        matches!(stranger, Err(ComponentError::LeftData { ref plugin }) if plugin == "app"),
        "{stranger:?}"
    );
    assert!(publish(&world, "app", "2.0.0", &authority_of("app")).await?);
    Ok(())
}
