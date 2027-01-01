use acloud_apps::{ComponentArtifact, ComponentError, ComponentGrant, ComponentStaging};
use acloud_core::iam::By;
use acloud_core::testing::committed;
use serde_json::json;
use sqlx::PgPool;

use crate::samples::source;
use crate::support::{SCOPE, TestResult, World, authority_of, spec, world};

const BLOBS: &str = "acloud:platform/config";
const ROUNDS: usize = 16;

async fn publish(
    world: &World,
    plugin: &str,
    version: &str,
    authority: &str,
) -> Result<(), ComponentError> {
    publish_from(world, (plugin, version), authority, None).await
}

async fn publish_from(
    world: &World,
    (plugin, version): (&str, &str),
    authority: &str,
    source: Option<&str>,
) -> Result<(), ComponentError> {
    let digest = blake3::hash(format!("{plugin}@{version}@{authority}").as_bytes()).to_hex();
    let manifest = json!({"capabilities": {"scopes": [BLOBS]}});
    committed(&world.cloud, async |tx| {
        acloud_apps::stage(
            tx,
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
                files: &[],
                registry_id: source,
                author: None,
            },
            &By::System("test"),
        )
        .await
        .map(drop)
    })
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
        plugin: "app",
        capability: BLOBS,
        resource: None,
    };
    committed(&world.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Grant(grant, &app.digest),
            &By::System("test"),
        )
        .await
    })
    .await?;
    world.trust("other", true).await?;
    let takeover = publish(&world, "app", "2.0.0", "other").await;
    assert!(
        matches!(takeover, Err(ComponentError::ForeignPublisher { ref plugin }) if plugin == "app"),
        "{takeover:?}"
    );
    assert_eq!(owners(&world, "app").await?, [authority_of("app")]);
    publish(&world, "app", "2.0.0", &authority_of("app")).await?;
    Ok(())
}

#[sqlx::test]
async fn an_app_is_only_updated_from_the_registry_it_came_from(db: PgPool) -> TestResult {
    let world = world(db)?;
    world.trust("maker", true).await?;
    for id in ["first", "second"] {
        let source = acloud_apps::PluginRegistry {
            id: id.to_owned(),
            name: id.to_owned(),
            url: format!("https://{id}.example.test/index.json"),
            ..source()
        };
        committed(&world.cloud, async |tx| {
            acloud_apps::registries::add(tx, &source, &By::System("test")).await
        })
        .await?;
    }
    publish_from(&world, ("app", "1.0.0"), "maker", Some("first")).await?;
    for other in [Some("second"), None] {
        let outcome = publish_from(&world, ("app", "2.0.0"), "maker", other).await;
        assert!(
            matches!(outcome, Err(ComponentError::OtherSource { ref plugin }) if plugin == "app"),
            "{outcome:?}"
        );
    }
    publish_from(&world, ("app", "2.0.0"), "maker", Some("first")).await?;
    Ok(())
}

#[sqlx::test]
async fn the_database_refuses_a_foreign_artifact_and_a_new_owner(db: PgPool) -> TestResult {
    let world = world(db)?;
    world.stage(spec("app")).await?;
    world.trust("other", true).await?;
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
        world.trust(authority, true).await?;
    }
    for round in 0..ROUNDS {
        let plugin = format!("plugin{round}");
        let (left, right) = tokio::join!(
            publish(&world, &plugin, "1.0.0", "left"),
            publish(&world, &plugin, "1.0.1", "right")
        );
        let winner = match (&left, &right) {
            (Ok(()), Err(ComponentError::ForeignPublisher { .. })) => "left",
            (Err(ComponentError::ForeignPublisher { .. }), Ok(())) => "right",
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
    world.trust("other", true).await?;
    world.turn("app", false).await?;
    world.uninstall("app").await?;

    let stranger = publish(&world, "app", "2.0.0", "other").await;

    assert!(
        matches!(stranger, Err(ComponentError::LeftData { ref plugin }) if plugin == "app"),
        "{stranger:?}"
    );
    publish(&world, "app", "2.0.0", &authority_of("app")).await?;
    Ok(())
}

#[sqlx::test]
async fn only_what_a_removed_app_left_is_forgotten(db: PgPool) -> TestResult {
    let world = world(db)?;
    world.stage(spec("app")).await?;
    let forget = async || {
        committed(&world.cloud, async |tx| {
            acloud_apps::forget(tx, "app", &By::System("test")).await
        })
        .await
    };

    assert!(matches!(forget().await, Err(acloud_base::Error::NotFound)));
    world.turn("app", false).await?;
    world.uninstall("app").await?;
    forget().await?;
    let left = acloud_apps::left_behind(&mut *world.cloud.connection().await?).await?;
    assert!(left.is_empty());
    Ok(())
}
