use acloud_apps::{ComponentError, ComponentGrant};
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_rights::{KNOWN_CAPABILITIES, SERVICE_IDENTITY_CAPABILITY};
use serde_json::json;
use sqlx::PgPool;

use crate::support::{SCOPE, TestResult, World, spec, world};

const BLOBS: &str = "acloud:platform/config";

fn grant<'a>(capability: &'a str, resource: Option<&'a str>) -> ComponentGrant<'a> {
    ComponentGrant {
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
    Ok(acloud_core::testing::rights::holds(
        &mut *world.cloud.connection().await?,
        SCOPE,
        generation,
        "app",
        capability,
        resource,
    )
    .await?)
}

#[sqlx::test]
async fn capabilities_are_denied_by_default_and_bound_to_the_declaration(db: PgPool) -> TestResult {
    let world = world(db)?;
    let manifest = json!({"capabilities": {"scopes": [BLOBS], "http": ["api.example.test"]}});
    let app = world.stage(spec("app").manifest(manifest)).await?;
    world.activate(&[&app]).await?;
    assert!(!allowed(&world, 1, BLOBS, None).await?);
    let undeclared = committed(&world.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Grant(grant("acloud:platform/identity", None), &app.digest),
            &By::System("test"),
        )
        .await
    })
    .await;
    assert!(matches!(undeclared, Err(ComponentError::NotDeclared)));
    committed(&world.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Grant(grant(BLOBS, Some("folder:7")), &app.digest),
            &By::System("test"),
        )
        .await
    })
    .await?;
    assert!(allowed(&world, 1, BLOBS, Some("folder:7")).await?);
    assert!(!allowed(&world, 1, BLOBS, Some("folder:8")).await?);
    assert!(!allowed(&world, 1, BLOBS, None).await?);
    committed(&world.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Grant(grant(BLOBS, None), &app.digest),
            &By::System("test"),
        )
        .await
    })
    .await?;
    assert!(allowed(&world, 1, BLOBS, Some("folder:8")).await?);
    assert!(
        !acloud_core::testing::rights::holds(
            &mut *world.cloud.connection().await?,
            "other",
            1,
            "app",
            BLOBS,
            None
        )
        .await?
    );
    committed(&world.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Grant(grant("http", None), &app.digest),
            &By::System("test"),
        )
        .await
    })
    .await?;
    assert!(allowed(&world, 1, "http", Some("api.example.test")).await?);
    assert!(!allowed(&world, 1, "http", Some("evil.example.test")).await?);
    let next = world
        .stage(spec("app").version("2.0.0").manifest(json!({})))
        .await?;
    world.activate(&[&next]).await?;
    assert!(!allowed(&world, 2, BLOBS, None).await?);
    assert!(allowed(&world, 1, BLOBS, None).await?);
    committed(&world.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Revoke(grant(BLOBS, None)),
            &By::System("test"),
        )
        .await
    })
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
    committed(&world.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Grant(grant(BLOBS, None), &app.digest),
            &By::System("test"),
        )
        .await
    })
    .await?;
    assert!(!allowed(&world, 1, SERVICE_IDENTITY_CAPABILITY, None).await?);
    committed(&world.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Grant(grant(SERVICE_IDENTITY_CAPABILITY, None), &app.digest),
            &By::System("test"),
        )
        .await
    })
    .await?;
    assert!(allowed(&world, 1, SERVICE_IDENTITY_CAPABILITY, None).await?);
    world.turn("app", false).await?;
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
    }, "serves": [{"path": "/app"}],
        "reads_all": [{"kinds": ["application/pdf"], "why": {"en": "Lists them"}}]});
    let app = world.stage(spec("app").manifest(manifest)).await?;
    world.activate(&[&app]).await?;
    for capability in KNOWN_CAPABILITIES {
        let resource = match capability {
            "inbound" => Some("7400"),
            "inbound-plain" => Some("7401"),
            other => named(other),
        };
        committed(&world.cloud, async |tx| {
            acloud_apps::permit(
                tx,
                SCOPE,
                acloud_apps::Change::Grant(grant(capability, resource), &app.digest),
                &By::System("test"),
            )
            .await
        })
        .await?;
    }
    let unknown = committed(&world.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Grant(grant("vendor:unheard", None), &app.digest),
            &By::System("test"),
        )
        .await
    })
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
    let (plain, encrypted) = (
        grant("inbound-plain", Some("7400")),
        grant("inbound", Some("7400")),
    );
    committed(&world.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Grant(plain, &old.digest),
            &By::System("test"),
        )
        .await
    })
    .await?;
    committed(&world.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Grant(encrypted, &new.digest),
            &By::System("test"),
        )
        .await
    })
    .await?;

    committed(&world.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Revoke(encrypted),
            &By::System("test"),
        )
        .await
    })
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
        "read-all" => Some("application/pdf"),
        "outbound-any" => Some("25"),
        "outbound" => Some("*.example.test:465"),
        _ => None,
    }
}

#[sqlx::test]
async fn every_change_of_a_right_raises_the_revision_once_and_a_repeated_one_does_not(
    db: PgPool,
) -> TestResult {
    let world = world(db)?;
    let app = world
        .stage(spec("app").manifest(json!({"capabilities": {"scopes": [BLOBS]}})))
        .await?;
    world.activate(&[&app]).await?;
    let revision = async || -> TestResult<i64> {
        let mut c = world.cloud.connection().await?;
        Ok(acloud_apps::standing(&mut c, SCOPE).await?.revision)
    };
    let mut before = revision().await?;
    let take = acloud_apps::Change::Revoke(grant(BLOBS, None));
    let give = acloud_apps::Change::Grant(grant(BLOBS, None), &app.digest);
    for (change, raised) in [(take, 1), (take, 0), (give, 1), (give, 0)] {
        committed(&world.cloud, async |tx| {
            acloud_apps::permit(tx, SCOPE, change, &By::System("test")).await
        })
        .await?;
        let after = revision().await?;
        assert_eq!(after - before, raised);
        before = after;
    }
    Ok(())
}

#[sqlx::test]
async fn an_update_does_not_give_back_reading_that_was_switched_off(db: PgPool) -> TestResult {
    let world = world(db)?;
    let manifest = json!({"capabilities": {"scopes": ["acloud:platform/files"]},
        "reads_all": [{"kinds": ["application/pdf"], "why": {"en": "Lists them"}}]});
    let old = world.stage(spec("app").manifest(manifest.clone())).await?;
    world.activate(&[&old]).await?;
    let reading = grant("read-all", Some("application/pdf"));
    for change in [true, false] {
        committed(&world.cloud, async |tx| {
            let change = if change {
                acloud_apps::Change::Grant(grant("read-all", Some("application/pdf")), &old.digest)
            } else {
                acloud_apps::Change::Revoke(reading)
            };
            acloud_apps::permit(tx, SCOPE, change, &By::System("test")).await
        })
        .await?;
    }

    let new = world
        .stage(spec("app").version("2.0.0").manifest(manifest))
        .await?;
    world.activate(&[&new]).await?;

    assert!(!allowed(&world, 1, "read-all", Some("application/pdf")).await?);
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM plugin_component_grants WHERE capability = 'read-all'",
    )
    .fetch_one(&world.db)
    .await?;
    assert_eq!(left, 0);
    Ok(())
}
