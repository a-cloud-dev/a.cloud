use acloud_apps::{
    ArtifactRef, ComponentArtifact, ComponentEdge, ComponentError, ComponentImport,
    ComponentInstall, ComponentStaging, Cutover, RequestedCapability,
};
use acloud_core::iam::By;
use acloud_core::testing::committed;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::support::{QUERY, SCOPE, TestResult, World, authority_of, edge, spec, world};

const READ: RequestedCapability<'static> = RequestedCapability {
    capability: "acloud:platform/config",
    resource: None,
};
const USERS: RequestedCapability<'static> = RequestedCapability {
    capability: "acloud:platform/identity",
    resource: None,
};

struct Package {
    version: &'static str,
    digest: String,
    blob: String,
    manifest: Value,
    imports: Vec<ComponentImport>,
}

impl Package {
    async fn build(world: &World, version: &'static str) -> TestResult<Self> {
        let content = format!("app@{version}").into_bytes();
        Ok(Self {
            version,
            digest: blake3::hash(&content).to_hex().to_string(),
            blob: world.store(content).await?,
            manifest: json!({"capabilities": {"scopes": ["acloud:platform/config", "acloud:platform/identity"], "http": []}}),
            imports: vec![ComponentImport::new(QUERY, true)],
        })
    }

    fn reference(&self) -> ArtifactRef {
        ArtifactRef::new("app", self.digest.clone())
    }

    fn install<'a>(
        &'a self,
        capabilities: &'a [RequestedCapability<'a>],
        connections: &'a [ComponentEdge],
        expected_revision: i64,
    ) -> ComponentInstall<'a> {
        ComponentInstall {
            page: None,
            scope: SCOPE,
            staging: ComponentStaging {
                artifact: ComponentArtifact {
                    plugin_id: "app",
                    version: self.version,
                    digest: &self.digest,
                    blob_hash: &self.blob,
                    authority: "publisher",
                },
                manifest: &self.manifest,
                imports: &self.imports,
                exports: &[],
                migrations: &[],
                files: &[],
                registry_id: None,
                author: None,
            },
            capabilities,
            connections,
            subscriptions: None,
            artwork: None,
            expected_revision,
            cutover: Cutover::Drain,
            turn_on: true,
        }
    }
}

async fn base(world: &World) -> TestResult<ArtifactRef> {
    world.trust("publisher", true).await?;
    let base = world.stage(spec("base").offers(QUERY)).await?;
    world.activate(&[&base]).await?;
    Ok(base)
}

async fn revision(world: &World) -> TestResult<i64> {
    Ok(
        acloud_apps::standing(&mut *world.cloud.connection().await?, SCOPE)
            .await?
            .revision,
    )
}

async fn traces(world: &World) -> TestResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM plugins WHERE id = 'app')
              + (SELECT count(*) FROM plugin_component_artifacts WHERE plugin_id = 'app')
              + (SELECT count(*) FROM plugin_component_grants WHERE plugin_id = 'app')
              + (SELECT count(*) FROM plugin_component_approvals WHERE consumer = 'app')",
    )
    .fetch_one(&world.db)
    .await?)
}

async fn granted(world: &World, generation: i64, capability: &str) -> TestResult<bool> {
    Ok(acloud_core::testing::rights::holds(
        &mut *world.cloud.connection().await?,
        SCOPE,
        generation,
        "app",
        capability,
        None,
    )
    .await?)
}

#[sqlx::test]
async fn install_stores_grants_connections_and_the_generation_at_once(db: PgPool) -> TestResult {
    let world = world(db)?;
    let base = base(&world).await?;
    let package = Package::build(&world, "1.0.0").await?;
    let connections = [edge(&package.reference(), QUERY, &base)];
    let capabilities = [READ, USERS];
    let install = package.install(&capabilities, &connections, revision(&world).await?);
    let planned = acloud_apps::plan(&world.cloud.base, &install, &By::System("test")).await?;
    assert_eq!(traces(&world).await?, 0);
    let (generation, _) = committed(&world.cloud, async |tx| {
        acloud_apps::install(tx, &install, &planned, &By::System("test")).await
    })
    .await?;
    assert_eq!(generation.graph, planned.graph);
    assert!(granted(&world, generation.generation, "acloud:platform/identity").await?);
    assert_eq!(
        world
            .provider_of(generation.generation, "app", QUERY)
            .await?,
        Some(base.digest.clone())
    );

    let update = Package::build(&world, "1.1.0").await?;
    let connections = [edge(&update.reference(), QUERY, &base)];
    let capabilities = [READ];
    let install = update.install(&capabilities, &connections, revision(&world).await?);
    let planned = acloud_apps::plan(&world.cloud.base, &install, &By::System("test")).await?;
    let (generation, _) = committed(&world.cloud, async |tx| {
        acloud_apps::install(tx, &install, &planned, &By::System("test")).await
    })
    .await?;
    assert!(granted(&world, generation.generation, "acloud:platform/config").await?);
    assert!(!granted(&world, generation.generation, "acloud:platform/identity").await?);
    let version: String = sqlx::query_scalar("SELECT version FROM plugins WHERE id = 'app'")
        .fetch_one(&world.db)
        .await?;
    assert_eq!(version, "1.1.0");
    Ok(())
}

#[sqlx::test]
async fn a_refused_install_leaves_nothing_behind(db: PgPool) -> TestResult {
    let world = world(db)?;
    let base = base(&world).await?;
    let package = Package::build(&world, "1.0.0").await?;
    let connections = [edge(&package.reference(), QUERY, &base)];
    let before = revision(&world).await?;

    let undeclared = [RequestedCapability {
        capability: "acloud:platform/jobs",
        resource: None,
    }];
    let install = package.install(&undeclared, &connections, before);
    let planned = acloud_apps::plan(&world.cloud.base, &install, &By::System("test")).await?;
    let refused = committed(&world.cloud, async |tx| {
        acloud_apps::install(tx, &install, &planned, &By::System("test")).await
    })
    .await;
    assert!(matches!(refused, Err(ComponentError::NotDeclared)));

    let unknown = [RequestedCapability {
        capability: "vendor:unheard",
        resource: None,
    }];
    let install = package.install(&unknown, &connections, before);
    let refused = acloud_apps::plan(&world.cloud.base, &install, &By::System("test")).await;
    assert!(matches!(
        refused,
        Err(ComponentError::UnsupportedCapability { .. })
    ));

    let install = package.install(&[], &[], before);
    let unconnected = acloud_apps::plan(&world.cloud.base, &install, &By::System("test")).await;
    assert!(matches!(unconnected, Err(ComponentError::Resolve(_))));

    let install = package.install(&[], &connections, before - 1);
    let stale = acloud_apps::plan(&world.cloud.base, &install, &By::System("test")).await;
    assert!(matches!(stale, Err(ComponentError::Conflict { .. })));
    let stale = committed(&world.cloud, async |tx| {
        acloud_apps::install(tx, &install, &planned, &By::System("test")).await
    })
    .await;
    assert!(matches!(stale, Err(ComponentError::Conflict { .. })));

    assert_eq!(traces(&world).await?, 0);
    assert_eq!(revision(&world).await?, before);
    Ok(())
}

#[sqlx::test]
async fn distrust_between_plan_and_commit_refuses_the_commit(db: PgPool) -> TestResult {
    let world = world(db)?;
    let base = base(&world).await?;
    let package = Package::build(&world, "1.0.0").await?;
    let connections = [edge(&package.reference(), QUERY, &base)];
    let capabilities = [READ];
    let install = package.install(&capabilities, &connections, revision(&world).await?);
    let planned = acloud_apps::plan(&world.cloud.base, &install, &By::System("test")).await?;
    world.trust("publisher", false).await?;
    let refused = committed(&world.cloud, async |tx| {
        acloud_apps::install(tx, &install, &planned, &By::System("test")).await
    })
    .await;
    assert!(matches!(refused, Err(ComponentError::AdmissionRefused)));
    assert_eq!(traces(&world).await?, 0);

    world.trust("publisher", true).await?;
    let _ = committed(&world.cloud, async |tx| {
        acloud_apps::install(tx, &install, &planned, &By::System("test")).await
    })
    .await?;
    let update = Package::build(&world, "1.1.0").await?;
    let connections = [edge(&update.reference(), QUERY, &base)];
    let install = update.install(&capabilities, &connections, revision(&world).await?);
    let planned = acloud_apps::plan(&world.cloud.base, &install, &By::System("test")).await?;
    committed(&world.cloud, async |tx| {
        acloud_apps::trust(
            tx,
            acloud_apps::Trust::Authority(&authority_of("base")),
            false,
            &By::System("test"),
        )
        .await
    })
    .await?;
    let refused = committed(&world.cloud, async |tx| {
        acloud_apps::install(tx, &install, &planned, &By::System("test")).await
    })
    .await;
    assert!(matches!(refused, Err(ComponentError::Resolve(_))));
    Ok(())
}

#[sqlx::test]
async fn an_install_refuses_an_interface_named_twice(db: PgPool) -> TestResult {
    let world = world(db)?;
    let base = base(&world).await?;
    let mut package = Package::build(&world, "1.0.0").await?;
    package.imports = vec![
        ComponentImport::new(QUERY, true),
        ComponentImport::new(QUERY, true),
    ];
    let connections = [edge(&package.reference(), QUERY, &base)];
    let install = package.install(&[READ, USERS], &connections, revision(&world).await?);

    let refused = acloud_apps::plan(&world.cloud.base, &install, &By::System("test")).await;

    assert!(
        matches!(
            refused,
            Err(ComponentError::Core(acloud_base::Error::Invalid { .. }))
        ),
        "{refused:?}"
    );
    assert_eq!(traces(&world).await?, 0);
    Ok(())
}

#[sqlx::test]
async fn an_app_put_in_place_meanwhile_does_not_break_the_look_ahead(db: PgPool) -> TestResult {
    let world = world(db)?;
    world.trust("publisher", true).await?;
    let package = Package {
        imports: Vec::new(),
        ..Package::build(&world, "1.0.0").await?
    };
    let install = package.install(&[], &[], 0);
    let by = By::System("test");
    let mut other = world.cloud.base.begin();
    drop(acloud_apps::stage(&mut other, &install.staging, &by).await?);

    let (planned, put) = tokio::join!(acloud_apps::plan(&world.cloud.base, &install, &by), async {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        other.commit().await
    });

    put?;
    assert_eq!(planned?.graph.order, [package.reference()]);
    Ok(())
}
