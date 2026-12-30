use acloud_apps::uninstall;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_rights::{Given, Grant, forget_app, give, take_back};
use serde_json::json;
use sqlx::PgPool;

use crate::support::{SCOPE, TestResult, World, spec, world};

const BLOBS: &str = "acloud:platform/config";

const fn grant(capability: &str) -> Grant<'_> {
    Grant {
        scope: SCOPE,
        app: "app",
        capability,
        resource: "",
    }
}

async fn installed(world: &World) -> TestResult<String> {
    let manifest = json!({"capabilities": {"scopes": [BLOBS]}});
    let app = world.stage(spec("app").manifest(manifest)).await?;
    world.activate(&[&app]).await?;
    Ok(app.digest)
}

async fn given(world: &World, capability: &str, digest: &str) -> TestResult<Given> {
    Ok(committed(&world.cloud, async |tx| {
        let c = tx.conn().await?;
        let by = By::System("test");
        let administrator = by.administering(&mut *c).await?;
        give(c, &grant(capability), digest, administrator).await
    })
    .await?)
}

#[sqlx::test]
async fn giving_checks_the_declaration_itself(db: PgPool) -> TestResult {
    let world = world(db)?;
    let digest = installed(&world).await?;

    let undeclared = given(&world, "acloud:platform/identity", &digest).await?;
    let unknown = given(&world, "acloud:platform/nothing", &digest).await?;

    assert!(matches!(undeclared, Given::Undeclared));
    assert!(matches!(unknown, Given::Unsupported));
    assert_eq!(world.audited("component.grant").await?, 0);
    assert!(matches!(given(&world, BLOBS, &digest).await?, Given::Done));
    assert_eq!(world.audited("component.grant").await?, 1);
    Ok(())
}

#[sqlx::test]
async fn a_refusal_and_its_end_each_leave_one_row(db: PgPool) -> TestResult {
    let world = world(db)?;
    let digest = installed(&world).await?;

    for _ in 0..2 {
        committed(&world.cloud, async |tx| {
            let c = tx.conn().await?;
            let by = By::System("test");
            let administrator = by.administering(&mut *c).await?;
            take_back(c, &grant(BLOBS), administrator).await
        })
        .await?;
    }
    assert_eq!(world.audited("component.revoke_grant").await?, 1);

    given(&world, BLOBS, &digest).await?;
    given(&world, BLOBS, &digest).await?;

    assert_eq!(world.audited("component.grant").await?, 1);
    Ok(())
}

async fn forgotten(world: &World) -> acloud_rights::Result<()> {
    committed(&world.cloud, async |tx| {
        forget_app(tx.conn().await?, "app", &By::System("test")).await
    })
    .await
}

async fn resources(world: &World) -> TestResult<i64> {
    Ok(sqlx::query_scalar("SELECT count(*) FROM plugin_resources")
        .fetch_one(&world.db)
        .await?)
}

#[sqlx::test]
async fn access_is_forgotten_only_for_a_removed_app(db: PgPool) -> TestResult {
    let world = world(db)?;
    installed(&world).await?;
    sqlx::query(
        "INSERT INTO plugin_resources (tenant, plugin_id, kind, resource_id, created_at)
         VALUES ('default', 'app', 'thing', '1', 0)",
    )
    .execute(&world.db)
    .await?;

    let refused = forgotten(&world).await;

    assert!(matches!(refused, Err(acloud_rights::Error::Conflict(_))));
    assert_eq!(resources(&world).await?, 1);
    committed(&world.cloud, async |tx| {
        acloud_apps::turn(tx, "app", false, &By::System("test")).await
    })
    .await?;
    committed(&world.cloud, async |tx| {
        uninstall(tx, "app", &By::System("test")).await
    })
    .await?;

    forgotten(&world).await?;

    assert_eq!(resources(&world).await?, 0);
    assert_eq!(world.audited("component.forget_access").await?, 1);
    Ok(())
}
