use acloud_base::{Ctx, Error};
use acloud_core::iam::{By, Client};
use acloud_core::plugins::{
    Activation, ArtifactRef, ComponentArtifact, ComponentError, ComponentGrant, ComponentInstall,
    ComponentStaging, ComponentSubscription, Cutover, PluginRegistry, Rollback,
};
use acloud_core::users::NewUser;
use serde_json::json;
use sqlx::PgPool;

use crate::support::{Chain, SCOPE, TestResult, World, chain, world};

type Tried = Vec<(&'static str, Result<(), ComponentError>)>;

const CONFIG: &str = "acloud:platform/config";

async fn administrator(world: &World, name: &str) -> TestResult<i64> {
    let created = world.cloud.users.create(
        &acloud_core::iam::By::System("test"),
        NewUser {
            username: name.to_owned(),
            display_name: name.to_owned(),
            email: None,
            password: "a long enough password".to_owned(),
            is_admin: true,
            quota_bytes: None,
        },
    );
    Ok(created.await?.id)
}

fn staging<'a>(app: &'a ArtifactRef, manifest: &'a serde_json::Value) -> ComponentStaging<'a> {
    ComponentStaging {
        artifact: ComponentArtifact {
            plugin_id: &app.plugin,
            version: "2.0.0",
            digest: "2222222222222222222222222222222222222222222222222222222222222222",
            blob_hash: "2222222222222222222222222222222222222222222222222222222222222222",
            authority: "authority-app",
        },
        manifest,
        imports: &[],
        exports: &[],
        migrations: &[],
        registry_id: None,
    }
}

async fn trying_installs(world: &World, chain: &Chain, by: &By<'_>) -> TestResult<Tried> {
    let plugins = &world.plugins;
    let expected_revision = plugins.generations.revision(SCOPE).await?;
    let artifacts = chain.all().map(Clone::clone);
    let manifest = json!({});
    let install = ComponentInstall {
        scope: SCOPE,
        staging: staging(&chain.app, &manifest),
        capabilities: &[],
        connections: &[],
        subscriptions: None,
        artwork: None,
        page: None,
        expected_revision,
        cutover: Cutover::Drain,
        turn_on: false,
    };
    let planned = plugins.generations.plan(SCOPE, &artifacts).await?;
    Ok(vec![
        ("plan", plugins.installer.plan(&install, by).await.map(drop)),
        (
            "preview_subscriptions",
            plugins
                .installer
                .preview_subscriptions(SCOPE, &install.staging, by)
                .await
                .map(drop),
        ),
        (
            "stage",
            plugins
                .installer
                .stage(&install.staging, by)
                .await
                .map(drop),
        ),
        (
            "install",
            plugins
                .installer
                .install(&install, &planned, by)
                .await
                .map(drop),
        ),
    ])
}

async fn trying_generations(world: &World, chain: &Chain, by: &By<'_>) -> TestResult<Tried> {
    let plugins = &world.plugins;
    let expected_revision = plugins.generations.revision(SCOPE).await?;
    let artifacts = chain.all().map(Clone::clone);
    let activation = Activation {
        scope: SCOPE,
        artifacts: &artifacts,
        expected_revision,
        cutover: Cutover::Drain,
    };
    let rollback = Rollback {
        scope: SCOPE,
        generation: 1,
        expected_revision,
        cutover: Cutover::Drain,
    };
    Ok(vec![
        (
            "activate",
            plugins
                .generations
                .activate(&activation, by)
                .await
                .map(drop),
        ),
        (
            "roll_back",
            plugins.generations.roll_back(&rollback, by).await.map(drop),
        ),
    ])
}

async fn trying_switches(world: &World, by: &By<'_>) -> Tried {
    let installer = &world.plugins.installer;
    vec![
        ("turn_on", installer.turn_on("base", by).await),
        (
            "want",
            installer.want("other", true, by).await.map_err(Into::into),
        ),
        ("uninstall", installer.uninstall("other", by).await),
        (
            "trust_authority",
            installer
                .trust_authority("stranger", true, by)
                .await
                .map_err(Into::into),
        ),
    ]
}

async fn trying_permissions(world: &World, chain: &Chain, by: &By<'_>) -> Tried {
    let permissions = &world.plugins.permissions;
    let grant = ComponentGrant {
        scope: SCOPE,
        plugin: "app",
        capability: CONFIG,
        resource: None,
    };
    let heard = ComponentSubscription {
        consumer: "app".to_owned(),
        consumer_digest: chain.app.digest.clone(),
        source: "base".to_owned(),
        name: "changed".to_owned(),
        approved: false,
        text: None,
        sender: None,
        undeclared: false,
    };
    vec![
        (
            "grant",
            permissions.grant(&grant, &chain.app.digest, by).await,
        ),
        ("revoke", permissions.revoke(&grant, by).await),
        (
            "approve",
            permissions.approve(SCOPE, &chain.query, false, by).await,
        ),
        ("subscribe", permissions.subscribe(SCOPE, &heard, by).await),
    ]
}

async fn trying_sources(world: &World, by: &By<'_>) -> Tried {
    let registries = &world.plugins.registries;
    let source = PluginRegistry {
        id: "source".to_owned(),
        name: "Source".to_owned(),
        url: "https://plugins.example.test/index.json".to_owned(),
        public_key_ed25519: "a".repeat(64),
        enabled: true,
        etag: String::new(),
        cached_index_json: json!({}),
        synced_at: None,
        sync_error: String::new(),
    };
    let results = [
        ("upsert", registries.upsert(&source, by).await.map(drop)),
        (
            "record_sync",
            registries.record_sync("source", "", by).await,
        ),
        (
            "update_cache",
            registries.update_cache("source", "", &json!({}), by).await,
        ),
        (
            "replace",
            world
                .plugins
                .artwork
                .replace("registry:source", &[], by)
                .await,
        ),
        (
            "trust_registry",
            world
                .plugins
                .installer
                .trust_registry("source", true, by)
                .await,
        ),
    ];
    results
        .into_iter()
        .map(|(name, outcome)| (name, outcome.map_err(Into::into)))
        .collect()
}

async fn everything(world: &World, chain: &Chain, by: &By<'_>) -> TestResult<Tried> {
    let mut tried = trying_installs(world, chain, by).await?;
    tried.extend(trying_generations(world, chain, by).await?);
    tried.extend(trying_switches(world, by).await);
    tried.extend(trying_permissions(world, chain, by).await);
    tried.extend(trying_sources(world, by).await);
    Ok(tried)
}

fn let_through(tried: Tried) -> Vec<&'static str> {
    tried
        .into_iter()
        .filter(|(_, outcome)| !matches!(outcome, Err(ComponentError::Core(Error::Forbidden))))
        .map(|(name, _)| name)
        .collect()
}

fn client() -> Client {
    Client {
        address: "192.0.2.7".to_owned(),
        agent: "test".to_owned(),
    }
}

async fn state(world: &World) -> TestResult<String> {
    Ok(sqlx::query_scalar(
        "SELECT concat_ws(' ',
             (SELECT string_agg(id || enabled, ',' ORDER BY id) FROM plugins),
             (SELECT revision || '/' || active_generation FROM plugin_component_scopes WHERE scope = $1),
             (SELECT count(*) FROM plugin_component_authorities),
             (SELECT count(*) FROM plugin_component_refusals),
             (SELECT count(*) FROM plugin_registries))",
    )
    .bind(SCOPE)
    .fetch_one(&world.db)
    .await?)
}

#[sqlx::test]
async fn only_who_is_administrator_now_changes_apps(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    let changes = [
        ("demoted", "UPDATE users SET is_admin = FALSE WHERE id = $1"),
        (
            "disabled",
            "UPDATE users SET is_disabled = TRUE WHERE id = $1",
        ),
    ];
    let before = state(&world).await?;
    for (name, change) in changes {
        let person = administrator(&world, name).await?;
        sqlx::query(change).bind(person).execute(&world.db).await?;

        let through = let_through(everything(&world, &chain, &world.cloud.by(person)).await?);

        assert!(through.is_empty(), "{name}: {through:?}");
    }
    let root = administrator(&world, "root").await?;
    let agent = |token| By::Person(Ctx::agent(root, token, &world.cloud.iam), client());
    for by in [agent(None), agent(Some(1)), By::SigningIn(client())] {
        let through = let_through(everything(&world, &chain, &by).await?);

        assert!(through.is_empty(), "{through:?}");
    }
    assert_eq!(state(&world).await?, before);
    let refused = everything(&world, &chain, &world.cloud.by(root))
        .await?
        .into_iter()
        .filter(|(_, outcome)| matches!(outcome, Err(ComponentError::Core(Error::Forbidden))))
        .count();
    assert_eq!(refused, 0);
    Ok(())
}

#[sqlx::test]
async fn two_administrators_and_a_withdrawn_role_do_not_block_each_other(db: PgPool) -> TestResult {
    let world = world(db)?;
    let chain = chain(&world).await?;
    world.activate(&chain.all()).await?;
    let (ann, ben) = (
        administrator(&world, "ann").await?,
        administrator(&world, "ben").await?,
    );
    for round in 0..20 {
        let (by_ann, by_ben) = (world.cloud.by(ann), world.cloud.by(ben));
        let is_admin = round % 2 == 0;
        let withdrawn = sqlx::query("UPDATE users SET is_admin = $2 WHERE id = $1")
            .bind(ben)
            .bind(is_admin)
            .execute(&world.db);
        let (first, second, third) = tokio::join!(
            world.plugins.installer.turn_on("base", &by_ann),
            world.plugins.installer.turn_on("base", &by_ben),
            withdrawn,
        );
        first?;
        third?;
        assert!(
            matches!(second, Ok(()) | Err(ComponentError::Core(Error::Forbidden))),
            "{second:?}"
        );
    }
    Ok(())
}
