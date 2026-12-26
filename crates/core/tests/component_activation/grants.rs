use acloud_core::plugins::{
    ComponentError, ComponentGrant, KNOWN_CAPABILITIES, SERVICE_IDENTITY_CAPABILITY,
};
use serde_json::json;
use sqlx::PgPool;

use crate::support::{SCOPE, TestResult, World, spec, world};

const BLOBS: &str = "acloud:platform/config";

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
        .grant_component_capability(&grant("acloud:platform/identity", None), &app.digest, None)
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

#[sqlx::test]
async fn only_known_capabilities_can_be_granted_or_count(db: PgPool) -> TestResult {
    let world = world(db)?;
    let manifest = json!({"capabilities": {
        "scopes": KNOWN_CAPABILITIES.iter().chain(&["vendor:unheard"]).collect::<Vec<_>>(),
        "http": ["api.example.test"],
    }, "ports": [
        {"name": "closed", "port": "7400", "encryption": "always"},
        {"name": "open", "port": "7401", "encryption": "later"},
    ], "signing": {"ticket_key": {}, "mail_key": {"kind": "rsa-sha256"}}, "lookups": {}, "connects": {
        "delivery": {"ports": [25], "hosts": "any"},
        "relay": {"ports": [465], "hosts": ["*.example.test"]},
    }, "serves": [{"path": "/app"}]});
    let app = world.stage(spec("app").manifest(manifest)).await?;
    world.activate(&[&app]).await?;
    for capability in KNOWN_CAPABILITIES {
        let resource = match capability {
            "inbound" => Some("7400"),
            "inbound-plain" => Some("7401"),
            other => named(other),
        };
        world
            .plugins
            .grant_component_capability(&grant(capability, resource), &app.digest, None)
            .await?;
    }
    let unknown = world
        .plugins
        .grant_component_capability(&grant("vendor:unheard", None), &app.digest, None)
        .await;
    assert!(matches!(
        unknown,
        Err(ComponentError::UnsupportedCapability { .. })
    ));
    sqlx::query(
        "INSERT INTO plugin_component_grants
         (scope, plugin_id, capability, resource, granted_at)
         VALUES ($1, 'app', 'vendor:unheard', '', 0)",
    )
    .bind(SCOPE)
    .execute(&world.db)
    .await?;
    assert!(!allowed(&world, 1, "vendor:unheard", None).await?);
    assert!(allowed(&world, 1, "acloud:platform/config", None).await?);
    Ok(())
}

#[sqlx::test]
async fn turning_a_port_off_takes_it_back_for_every_version(db: PgPool) -> TestResult {
    let world = world(db)?;
    let version = |encryption: &str| json!({"ports": [{"name": "scan", "port": "7400", "encryption": encryption}]});
    let old = world.stage(spec("app").manifest(version("later"))).await?;
    let new = world
        .stage(spec("app").version("2.0.0").manifest(version("always")))
        .await?;
    let plugins = &world.plugins;
    let (plain, encrypted) = (
        grant("inbound-plain", Some("7400")),
        grant("inbound", Some("7400")),
    );
    plugins
        .grant_component_capability(&plain, &old.digest, None)
        .await?;
    plugins
        .grant_component_capability(&encrypted, &new.digest, None)
        .await?;

    plugins
        .revoke_component_capability(&encrypted, None)
        .await?;

    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM plugin_component_grants")
        .fetch_one(&world.db)
        .await?;
    assert_eq!(left, 0);
    let noted: Option<String> = sqlx::query_scalar(
        "SELECT details ->> 'alsoTakenBack' FROM audit_events
         WHERE action = 'component.revoke_grant'",
    )
    .fetch_one(&world.db)
    .await?;
    assert_eq!(noted.as_deref(), Some("inbound-plain"));
    Ok(())
}

fn named(capability: &str) -> Option<&'static str> {
    match capability {
        "serve" => Some("/app"),
        "signing" => Some("ticket_key"),
        "own-signing" => Some("mail_key"),
        "outbound-any" => Some("25"),
        "outbound" => Some("*.example.test:465"),
        _ => None,
    }
}
