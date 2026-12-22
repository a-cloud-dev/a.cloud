use acloud_core::plugins::{ComponentError, ComponentGrant, SERVICE_IDENTITY_CAPABILITY};
use serde_json::json;
use sqlx::PgPool;

use crate::support::{SCOPE, TestResult, World, spec, world};

const BLOBS: &str = "acloud:platform/blobs";

fn grant<'a>(capability: &'a str, resource: Option<&'a str>) -> ComponentGrant<'a> {
    ComponentGrant {
        scope: SCOPE,
        plugin: "app",
        capability,
        resource,
    }
}

async fn allowed(
    world: &World,
    generation: i64,
    capability: &str,
    resource: Option<&str>,
) -> TestResult<bool> {
    Ok(world
        .plugins
        .component_capability(SCOPE, generation, "app", capability, resource)
        .await?)
}

#[sqlx::test]
async fn capabilities_are_denied_by_default_and_bound_to_the_declaration(db: PgPool) -> TestResult {
    let world = world(db)?;
    let manifest = json!({"capabilities": {"scopes": [BLOBS], "http": ["api.example.test"]}});
    let app = world.stage(spec("app").manifest(manifest)).await?;
    world.activate(&[&app]).await?;
    assert!(!allowed(&world, 1, BLOBS, None).await?);
    let undeclared = world
        .plugins
        .grant_component_capability(&grant("acloud:platform/secrets", None), &app.digest, None)
        .await;
    assert!(matches!(undeclared, Err(ComponentError::NotDeclared)));
    world
        .plugins
        .grant_component_capability(&grant(BLOBS, Some("folder:7")), &app.digest, None)
        .await?;
    assert!(allowed(&world, 1, BLOBS, Some("folder:7")).await?);
    assert!(!allowed(&world, 1, BLOBS, Some("folder:8")).await?);
    assert!(!allowed(&world, 1, BLOBS, None).await?);
    world
        .plugins
        .grant_component_capability(&grant(BLOBS, None), &app.digest, None)
        .await?;
    assert!(allowed(&world, 1, BLOBS, Some("folder:8")).await?);
    assert!(
        !world
            .plugins
            .component_capability("other", 1, "app", BLOBS, None)
            .await?
    );
    world
        .plugins
        .grant_component_capability(&grant("http", None), &app.digest, None)
        .await?;
    assert!(allowed(&world, 1, "http", Some("api.example.test")).await?);
    assert!(!allowed(&world, 1, "http", Some("evil.example.test")).await?);
    let next = world
        .stage(spec("app").version("2.0.0").manifest(json!({})))
        .await?;
    world.activate(&[&next]).await?;
    assert!(!allowed(&world, 2, BLOBS, None).await?);
    assert!(allowed(&world, 1, BLOBS, None).await?);
    world
        .plugins
        .revoke_component_capability(&grant(BLOBS, None), None)
        .await?;
    assert!(!allowed(&world, 1, BLOBS, Some("folder:8")).await?);
    assert!(allowed(&world, 1, BLOBS, Some("folder:7")).await?);
    assert_eq!(world.audited("component.grant").await?, 3);
    assert_eq!(world.audited("component.revoke_grant").await?, 1);
    Ok(())
}

#[sqlx::test]
async fn a_service_identity_needs_its_own_grant_and_ends_with_the_plugin(db: PgPool) -> TestResult {
    let world = world(db)?;
    let manifest = json!({"capabilities": {"scopes": [SERVICE_IDENTITY_CAPABILITY, BLOBS]}});
    let app = world.stage(spec("app").manifest(manifest)).await?;
    world.activate(&[&app]).await?;
    world
        .plugins
        .grant_component_capability(&grant(BLOBS, None), &app.digest, None)
        .await?;
    assert!(!allowed(&world, 1, SERVICE_IDENTITY_CAPABILITY, None).await?);
    world
        .plugins
        .grant_component_capability(&grant(SERVICE_IDENTITY_CAPABILITY, None), &app.digest, None)
        .await?;
    assert!(allowed(&world, 1, SERVICE_IDENTITY_CAPABILITY, None).await?);
    world
        .plugins
        .set_component_desired_enabled("app", false, None)
        .await?;
    assert!(!allowed(&world, 1, SERVICE_IDENTITY_CAPABILITY, None).await?);
    Ok(())
}
