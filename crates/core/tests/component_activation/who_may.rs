use acloud_apps::{
    ArtifactRef, Change, ComponentArtifact, ComponentError, ComponentGrant, ComponentInstall,
    ComponentStaging, ComponentSubscription, Cutover, Expected, PluginRegistry, Schema, To, switch,
    turn, uninstall,
};
use acloud_base::{Ctx, Error};
use acloud_core::iam::{By, Client};
use acloud_core::testing::committed;
use acloud_core::testing::plugin_store::stores;
use acloud_core::users::NewUser;
use serde_json::json;
use sqlx::PgPool;

use crate::support::{Chain, SCOPE, TestResult, World, chain, world};

type Tried = Vec<(&'static str, Result<(), ComponentError>)>;

const CONFIG: &str = "acloud:platform/config";

pub async fn administrator(world: &World, name: &str) -> TestResult<i64> {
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
    let expected_revision = acloud_apps::standing(&mut *world.cloud.connection().await?, SCOPE)
        .await?
        .revision;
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
    let planned =
        acloud_apps::plan_switch(&world.cloud.base, SCOPE, &artifacts, &By::System("test")).await?;
    Ok(vec![
        (
            "plan_switch",
            acloud_apps::plan_switch(&world.cloud.base, SCOPE, &artifacts, by)
                .await
                .map(drop),
        ),
        (
            "plan",
            acloud_apps::plan(&world.cloud.base, &install, by)
                .await
                .map(drop),
        ),
        (
            "preview",
            acloud_apps::preview(&world.cloud.base, SCOPE, &install.staging, by)
                .await
                .map(drop),
        ),
        (
            "stage",
            committed(&world.cloud, async |tx| {
                acloud_apps::stage(tx, &install.staging, by).await
            })
            .await
            .map(drop),
        ),
        (
            "install",
            committed(&world.cloud, async |tx| {
                acloud_apps::install(tx, &install, &planned, by).await
            })
            .await
            .map(drop),
        ),
    ])
}

async fn trying_generations(world: &World, chain: &Chain, by: &By<'_>) -> TestResult<Tried> {
    let expected_revision = acloud_apps::standing(&mut *world.cloud.connection().await?, SCOPE)
        .await?
        .revision;
    let artifacts = chain.all().map(Clone::clone);
    let mut tried = Vec::new();
    for (name, to) in [
        ("switch to releases", To::Releases(&artifacts)),
        ("switch to a generation", To::Generation(1)),
    ] {
        let mut tx = world.cloud.base.begin();
        let expected = Expected::Revision(expected_revision);
        let outcome = switch(&mut tx, SCOPE, to, expected, Cutover::Drain, by).await;
        tried.push((name, outcome.map(drop)));
    }
    Ok(tried)
}

async fn trying_switches(world: &World, by: &By<'_>) -> Tried {
    vec![
        ("turn", {
            let mut tx = world.cloud.base.begin();
            turn(&mut tx, "app", false, by).await
        }),
        ("uninstall", {
            let mut tx = world.cloud.base.begin();
            uninstall(&mut tx, "other", by).await
        }),
        (
            "forget",
            committed(&world.cloud, async |tx| {
                acloud_apps::forget(tx, "gone", by).await
            })
            .await
            .map_err(Into::into),
        ),
        ("prepare", {
            let schema = Schema::Package {
                manifest: &json!({}),
                migrations: &[],
            };
            acloud_apps::prepare(
                &stores(&world.cloud),
                &world.cloud.base,
                ("app", schema),
                by,
            )
            .await
            .map_err(|error| match error {
                acloud_store::Error::Base(error) => error.into(),
                other => Error::invalid("prepare", other.to_string()).into(),
            })
        }),
        (
            "trust_authority",
            committed(&world.cloud, async |tx| {
                acloud_apps::trust(tx, acloud_apps::Trust::Authority("stranger"), true, by).await
            })
            .await,
        ),
    ]
}

async fn trying_permissions(world: &World, chain: &Chain, by: &By<'_>) -> Tried {
    let grant = ComponentGrant {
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
    let mut tried = Vec::new();
    for (name, change) in [
        ("grant", Change::Grant(grant, &chain.app.digest)),
        ("revoke", Change::Revoke(grant)),
        ("connect", Change::Connect(&chain.query)),
        ("disconnect", Change::Disconnect(&chain.query)),
    ] {
        let mut tx = world.cloud.base.begin();
        let outcome = acloud_apps::permit(&mut tx, SCOPE, change, by).await;
        tried.push((name, outcome));
    }
    let mut tx = world.cloud.base.begin();
    tried.push(("hear", acloud_apps::hear(&mut tx, SCOPE, &heard, by).await));
    tried
}

async fn trying_sources(world: &World, by: &By<'_>) -> Tried {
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
        (
            "add",
            committed(&world.cloud, async |tx| {
                acloud_apps::registries::add(tx, &source, by).await
            })
            .await
            .map(drop),
        ),
        (
            "record_sync",
            committed(&world.cloud, async |tx| {
                acloud_apps::registries::record_sync(tx, &source, "", by).await
            })
            .await,
        ),
        (
            "keep_index",
            committed(&world.cloud, async |tx| {
                acloud_apps::registries::keep_index(tx, &source, "", &json!({}), by).await
            })
            .await,
        ),
        (
            "replace",
            committed(&world.cloud, async |tx| {
                acloud_apps::artwork::replace(tx, "registry:source", &[], by).await
            })
            .await,
        ),
        (
            "trust_registry",
            committed(&world.cloud, async |tx| {
                acloud_apps::trust(tx, acloud_apps::Trust::Registry("source"), true, by).await
            })
            .await
            .map_err(|error| match error {
                ComponentError::Core(error) => error,
                other => Error::invalid("trust", other.to_string()),
            }),
        ),
    ];
    results
        .into_iter()
        .map(|(name, outcome)| (name, outcome.map_err(Into::into)))
        .collect()
}

pub async fn everything(world: &World, chain: &Chain, by: &By<'_>) -> TestResult<Tried> {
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

pub fn client() -> Client {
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
        world.cloud.by(administrator(&world, "ann").await?),
        administrator(&world, "ben").await?,
    );
    let by_ben = world.cloud.by(ben);
    for round in 0..20 {
        let is_admin = round % 2 == 0;
        let withdrawn = sqlx::query("UPDATE users SET is_admin = $2 WHERE id = $1")
            .bind(ben)
            .bind(is_admin)
            .execute(&world.db);
        let change = if is_admin {
            Change::Disconnect(&chain.query)
        } else {
            Change::Connect(&chain.query)
        };
        let (first, second, connected, third) = tokio::join!(
            turned(&world, is_admin, &ann),
            turned(&world, !is_admin, &by_ben),
            permitted(&world, change, &by_ben),
            withdrawn,
        );
        first?;
        third?;
        for changed in [second, connected] {
            assert!(
                matches!(
                    changed,
                    Ok(()) | Err(ComponentError::Core(Error::Forbidden))
                ),
                "{changed:?}"
            );
        }
    }
    Ok(())
}

pub async fn turned(world: &World, is_on: bool, by: &By<'_>) -> Result<(), ComponentError> {
    let mut tx = world.cloud.base.begin();
    turn(&mut tx, "base", is_on, by).await?;
    Ok(tx.commit().await?)
}

pub async fn permitted(
    world: &World,
    change: Change<'_>,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    let mut tx = world.cloud.base.begin();
    acloud_apps::permit(&mut tx, SCOPE, change, by).await?;
    Ok(tx.commit().await?)
}
