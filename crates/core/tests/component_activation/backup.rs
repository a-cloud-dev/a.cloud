use acloud_apps::{ComponentGrant, Cutover};
use acloud_core::backup::AppKey;
use acloud_core::iam::By;
use acloud_core::testing::committed;
use acloud_rights::Hop;
use serde_json::json;
use sqlx::PgPool;

use crate::support::{
    Chain, QUERY, SCOPE, STORE, TestResult, World, authority_of, chain, empty_world, spec, world,
};

const KEY: AppKey<'static> = AppKey {
    value: "base64:test-key-for-the-backup-tests",
    from_environment: true,
};
const WORDS: &str = "words of the holder";
const BLOBS: &str = "acloud:platform/config";
const TABLES: [&str; 15] = [
    "plugins",
    "plugin_component_authorities",
    "plugin_component_publishers",
    "plugin_component_artifacts",
    "plugin_component_imports",
    "plugin_component_exports",
    "plugin_component_scopes",
    "plugin_component_approvals",
    "plugin_component_generations",
    "plugin_component_members",
    "plugin_component_edges",
    "plugin_component_revoked_edges",
    "plugin_component_grants",
    "plugin_component_earlier_editions",
    "plugin_component_files",
];

pub async fn restored(source: &World) -> TestResult<World> {
    let backup = tempfile::tempdir()?;
    source.cloud.backups.create(backup.path(), KEY).await?;
    let target = empty_world(&source.db).await?;
    let revision = rights_revision(&target).await?;
    target.cloud.backups.restore(backup.path(), KEY).await?;
    assert!(rights_revision(&target).await? > revision);
    Ok(target)
}

async fn rows_of(world: &World, table: &str) -> TestResult<String> {
    let sql = format!(
        "SELECT COALESCE(string_agg(j, E'\\n' ORDER BY j), '')
         FROM (SELECT row_to_json(t)::text AS j FROM \"{table}\" t) x"
    );
    Ok(sqlx::query_scalar(&sql).fetch_one(&world.db).await?)
}

async fn rights_revision(world: &World) -> TestResult<i64> {
    Ok(
        sqlx::query_scalar("SELECT revision FROM plugin_rights_revision")
            .fetch_one(&world.db)
            .await?,
    )
}

async fn hops(world: &World) -> TestResult<Vec<Option<Hop>>> {
    let mut answers = Vec::new();
    for generation in [1, 2] {
        for (consumer, interface) in [("app", QUERY), ("middle", STORE)] {
            answers.push(world.hop(SCOPE, generation, consumer, interface).await?);
        }
    }
    Ok(answers)
}

async fn highest_serial(world: &World) -> TestResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT max(serial) FROM (
             SELECT serial FROM plugin_component_approvals
             UNION ALL SELECT approval_serial FROM plugin_component_edges) used",
    )
    .fetch_one(&world.db)
    .await?)
}

async fn populate(world: &World) -> TestResult<Chain> {
    let chain = chain(world).await?;
    for trusted in [false, true] {
        committed(&world.cloud, async |tx| {
            acloud_apps::trust(
                tx,
                acloud_apps::Trust::Authority(&authority_of("base")),
                trusted,
                &By::System("test"),
            )
            .await
        })
        .await?;
        world.turn("base", trusted).await?;
    }
    let holder = world
        .stage(
            spec("holder")
                .brings("words/en.txt", WORDS)
                .manifest(json!({"capabilities": {"scopes": [BLOBS]}})),
        )
        .await?;
    let grant = ComponentGrant {
        plugin: "holder",
        capability: BLOBS,
        resource: Some("folder:7"),
    };
    committed(&world.cloud, async |tx| {
        acloud_apps::permit(
            tx,
            SCOPE,
            acloud_apps::Change::Grant(grant, &holder.digest),
            &By::System("test"),
        )
        .await
    })
    .await?;
    world
        .activate(&[&chain.app, &chain.middle, &chain.base, &holder])
        .await?;
    let next = world
        .stage(spec("base").version("1.1.0").offers(STORE))
        .await?;
    world.approve(&chain.middle, STORE, &next).await?;
    world
        .activate_in(
            SCOPE,
            &[&chain.app, &chain.middle, &next, &holder],
            Cutover::Revoke,
        )
        .await?;
    Ok(chain)
}

#[sqlx::test]
async fn a_restored_graph_answers_as_before_and_keeps_its_bytes(db: PgPool) -> TestResult {
    let source = world(db)?;
    let chain = populate(&source).await?;
    let before = hops(&source).await?;
    assert!(before[1].is_none());
    assert!([0, 2, 3].iter().all(|at| before[*at].is_some()));

    let target = restored(&source).await?;

    for table in TABLES {
        assert_eq!(
            rows_of(&source, table).await?,
            rows_of(&target, table).await?,
            "table {table}"
        );
    }
    assert_eq!(hops(&target).await?, before);
    let words = blake3::hash(WORDS.as_bytes()).to_hex();
    let brought = target.cloud.blobs.start(&words, u64::MAX).await?;
    assert_eq!(brought, WORDS.as_bytes());
    for hop in before.iter().flatten() {
        let bytes = target
            .cloud
            .blobs
            .start(&hop.provider_blob_hash, u64::MAX)
            .await?;
        assert_eq!(
            blake3::hash(&bytes).to_hex().as_str(),
            hop.provider_blob_hash
        );
    }
    assert!(
        acloud_core::testing::rights::holds(
            &mut *target.cloud.connection().await?,
            SCOPE,
            2,
            "holder",
            BLOBS,
            Some("folder:7")
        )
        .await?
    );
    let highest = highest_serial(&target).await?;
    let extra = target.stage(spec("extra").needs(STORE)).await?;
    target.approve(&extra, STORE, &chain.base).await?;
    let fresh: i64 = sqlx::query_scalar(
        "SELECT serial FROM plugin_component_approvals WHERE consumer = 'extra'",
    )
    .fetch_one(&target.db)
    .await?;
    assert!(fresh > highest, "serial {fresh} after {highest}");
    let rewrite = sqlx::query("UPDATE plugin_component_members SET position = 9")
        .execute(&target.db)
        .await;
    assert!(rewrite.is_err());
    target.turn("middle", false).await?;
    assert_eq!(hops(&target).await?, [None, None, None, None]);
    Ok(())
}

#[sqlx::test]
async fn an_approval_revoked_before_the_backup_cannot_be_revived_by_its_serial(
    db: PgPool,
) -> TestResult {
    let source = world(db)?;
    let chain = chain(&source).await?;
    source.activate(&chain.all()).await?;
    let spent = highest_serial(&source).await?;
    source.revoke(&chain.store).await?;

    let target = restored(&source).await?;
    target.approve(&chain.middle, STORE, &chain.base).await?;

    assert_eq!(target.provider_of(1, "middle", STORE).await?, None);
    let fresh: i64 = sqlx::query_scalar(
        "SELECT serial FROM plugin_component_approvals WHERE consumer = 'middle'",
    )
    .fetch_one(&target.db)
    .await?;
    assert!(fresh > spent, "serial {fresh} was already spent");
    Ok(())
}

#[sqlx::test]
async fn a_restore_ends_every_key_of_a_manager(db: PgPool) -> TestResult {
    let (world, _, _, key) = crate::managed::started(db).await?;

    let target = restored(&world).await?;

    let ended: Option<String> =
        sqlx::query_scalar("SELECT ended_why FROM app_manager_keys WHERE id = $1")
            .bind(key.id)
            .fetch_one(&target.db)
            .await?;
    assert_eq!(ended.as_deref(), Some("restore"));
    Ok(())
}
