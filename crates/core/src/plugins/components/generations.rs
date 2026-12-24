use std::collections::BTreeMap;

use sqlx::PgConnection;

use crate::secret::unix_now;

use super::super::Plugins;
use super::resolve::{
    ArtifactRef, BoundEdge, ComponentCandidate, ComponentEdge, ComponentImport, Graph,
};

pub const KEPT_EARLIER_GENERATIONS: usize = 5;

const LOCK_SCOPE: &str = include_str!("../../../sql/plugins/lock_component_scope.sql");
const LOAD_ARTIFACTS: &str = include_str!("../../../sql/plugins/load_component_artifacts.sql");
const LOAD_APPROVALS: &str = include_str!("../../../sql/plugins/load_component_approvals.sql");
const LOAD_UNBOUND: &str = "SELECT m.plugin_id, i.interface_id
    FROM plugin_component_members m
    JOIN plugin_component_imports i ON (i.plugin_id, i.digest) = (m.plugin_id, m.digest)
    WHERE m.scope = $1 AND m.generation = $2 AND NOT EXISTS (
        SELECT 1 FROM plugin_component_edges e
        WHERE (e.scope, e.generation, e.consumer, e.interface_id)
            = (m.scope, m.generation, m.plugin_id, i.interface_id))";

const LOAD_OPTIONAL: &str = "SELECT m.plugin_id, i.interface_id
    FROM plugin_component_members m
    JOIN plugin_component_imports i ON (i.plugin_id, i.digest) = (m.plugin_id, m.digest)
    WHERE m.scope = $1 AND m.generation = $2 AND NOT i.required";
const LOAD_EDGES: &str = include_str!("../../../sql/plugins/load_component_edges.sql");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generation {
    pub scope: String,
    pub generation: i64,
    pub revision: i64,
    pub rollback_of: Option<i64>,
    pub graph: Graph,
}

#[derive(sqlx::FromRow)]
pub(super) struct ScopeState {
    pub(super) revision: i64,
    pub(super) active_generation: i64,
}

#[derive(sqlx::FromRow)]
struct ArtifactRow {
    plugin_id: String,
    digest: String,
    trusted: bool,
    authority_epoch: i64,
    enabled: bool,
    plugin_epoch: i64,
    imports: Vec<String>,
    required: Vec<bool>,
    exports: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct ApprovalRow {
    consumer: String,
    consumer_digest: String,
    interface_id: String,
    provider: String,
    provider_digest: String,
    serial: i64,
}

pub(super) struct Candidates {
    pub(super) components: Vec<ComponentCandidate>,
    pub(super) epochs: BTreeMap<String, (i64, i64)>,
    pub(super) approvals: Vec<(ComponentEdge, i64)>,
}

pub(super) async fn lock_scope(tx: &mut PgConnection, scope: &str) -> crate::Result<ScopeState> {
    Ok(sqlx::query_as(LOCK_SCOPE).bind(scope).fetch_one(tx).await?)
}

pub(super) async fn bump_revision(tx: &mut PgConnection, scope: &str) -> crate::Result<()> {
    sqlx::query("UPDATE plugin_component_scopes SET revision = revision + 1 WHERE scope = $1")
        .bind(scope)
        .execute(tx)
        .await?;
    Ok(())
}

pub(super) async fn lock_artifacts(
    tx: &mut PgConnection,
    artifacts: &[ArtifactRef],
) -> crate::Result<()> {
    let (plugins, digests) = columns(artifacts);
    sqlx::query("SELECT id FROM plugins WHERE id = ANY($1) ORDER BY id FOR SHARE")
        .bind(&plugins)
        .fetch_all(&mut *tx)
        .await?;
    sqlx::query(
        "SELECT id FROM plugin_component_authorities WHERE id IN (
             SELECT authority FROM plugin_component_artifacts
             WHERE (plugin_id, digest) IN (SELECT * FROM unnest($1::text[], $2::text[])))
         ORDER BY id FOR SHARE",
    )
    .bind(&plugins)
    .bind(&digests)
    .fetch_all(tx)
    .await?;
    Ok(())
}

fn columns(artifacts: &[ArtifactRef]) -> (Vec<&str>, Vec<&str>) {
    artifacts
        .iter()
        .map(|a| (a.plugin.as_str(), a.digest.as_str()))
        .unzip()
}

pub(super) async fn load_candidates(
    tx: &mut PgConnection,
    scope: &str,
    artifacts: &[ArtifactRef],
) -> Result<Candidates, super::error::ComponentError> {
    let (plugins, digests) = columns(artifacts);
    let rows: Vec<ArtifactRow> = sqlx::query_as(LOAD_ARTIFACTS)
        .bind(&plugins)
        .bind(&digests)
        .fetch_all(&mut *tx)
        .await?;
    let unknown = artifacts.iter().find(|wanted| {
        !rows
            .iter()
            .any(|row| row.plugin_id == wanted.plugin && row.digest == wanted.digest)
    });
    if let Some(wanted) = unknown {
        return Err(super::error::ComponentError::UnknownArtifact {
            plugin: wanted.plugin.clone(),
            digest: wanted.digest.clone(),
        });
    }
    let approvals: Vec<ApprovalRow> = sqlx::query_as(LOAD_APPROVALS)
        .bind(scope)
        .bind(&plugins)
        .bind(&digests)
        .fetch_all(tx)
        .await?;
    let epochs = rows
        .iter()
        .map(|r| (r.plugin_id.clone(), (r.plugin_epoch, r.authority_epoch)))
        .collect();
    Ok(Candidates {
        components: rows.into_iter().map(candidate).collect(),
        epochs,
        approvals: approvals.into_iter().map(approval).collect(),
    })
}

fn candidate(row: ArtifactRow) -> ComponentCandidate {
    ComponentCandidate {
        artifact: ArtifactRef::new(row.plugin_id, row.digest),
        trusted: row.trusted,
        enabled: row.enabled,
        imports: row
            .imports
            .into_iter()
            .zip(row.required)
            .map(|(interface, required)| ComponentImport::new(interface, required))
            .collect(),
        exports: row.exports,
    }
}

fn approval(row: ApprovalRow) -> (ComponentEdge, i64) {
    let edge = ComponentEdge {
        consumer: row.consumer,
        consumer_digest: row.consumer_digest,
        interface: row.interface_id,
        provider: row.provider,
        provider_digest: row.provider_digest,
    };
    (edge, row.serial)
}

pub(super) async fn load_graph(
    tx: &mut PgConnection,
    scope: &str,
    generation: i64,
) -> crate::Result<Option<(Option<i64>, Graph)>> {
    let header: Option<Option<i64>> = sqlx::query_scalar(
        "SELECT rollback_of FROM plugin_component_generations
         WHERE scope = $1 AND generation = $2",
    )
    .bind(scope)
    .bind(generation)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(rollback_of) = header else {
        return Ok(None);
    };
    let members: Vec<(String, String)> = sqlx::query_as(
        "SELECT plugin_id, digest FROM plugin_component_members
         WHERE scope = $1 AND generation = $2 ORDER BY position",
    )
    .bind(scope)
    .bind(generation)
    .fetch_all(&mut *tx)
    .await?;
    let unbound: Vec<(String, String)> = sqlx::query_as(LOAD_UNBOUND)
        .bind(scope)
        .bind(generation)
        .fetch_all(&mut *tx)
        .await?;
    let optional: Vec<(String, String)> = sqlx::query_as(LOAD_OPTIONAL)
        .bind(scope)
        .bind(generation)
        .fetch_all(&mut *tx)
        .await?;
    let edges: Vec<BoundEdge> = sqlx::query_as(LOAD_EDGES)
        .bind(scope)
        .bind(generation)
        .fetch_all(tx)
        .await?;
    let order = members
        .into_iter()
        .map(|(plugin, digest)| ArtifactRef::new(plugin, digest))
        .collect();
    let graph = Graph {
        order,
        edges,
        unbound: unbound.into_iter().collect(),
        optional: optional.into_iter().collect(),
    };
    Ok(Some((rollback_of, graph)))
}

pub(super) async fn insert_generation(
    tx: &mut PgConnection,
    generation: &Generation,
    candidates: &Candidates,
    actor: Option<i64>,
) -> crate::Result<()> {
    sqlx::query(
        "INSERT INTO plugin_component_generations
         (scope, generation, rollback_of, created_at, created_by) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(&generation.scope)
    .bind(generation.generation)
    .bind(generation.rollback_of)
    .bind(unix_now())
    .bind(actor)
    .execute(&mut *tx)
    .await?;
    for (position, member) in (0_i32..).zip(&generation.graph.order) {
        let (plugin_epoch, authority_epoch) = candidates
            .epochs
            .get(&member.plugin)
            .copied()
            .ok_or(crate::Error::NotFound)?;
        sqlx::query(
            "INSERT INTO plugin_component_members
             (scope, generation, plugin_id, digest, position, plugin_epoch, authority_epoch)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(&generation.scope)
        .bind(generation.generation)
        .bind(&member.plugin)
        .bind(&member.digest)
        .bind(position)
        .bind(plugin_epoch)
        .bind(authority_epoch)
        .execute(&mut *tx)
        .await?;
    }
    insert_edges(tx, generation, candidates).await
}

async fn insert_edges(
    tx: &mut PgConnection,
    generation: &Generation,
    candidates: &Candidates,
) -> crate::Result<()> {
    for edge in &generation.graph.edges {
        let serial = candidates
            .approvals
            .iter()
            .find(|(approved, _)| is_same(approved, edge))
            .map(|(_, serial)| *serial)
            .ok_or(crate::Error::NotFound)?;
        sqlx::query(
            "INSERT INTO plugin_component_edges
             (scope, generation, consumer, interface_id, provider, provider_export, required,
              approval_serial)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(&generation.scope)
        .bind(generation.generation)
        .bind(&edge.consumer)
        .bind(&edge.interface)
        .bind(&edge.provider)
        .bind(&edge.export)
        .bind(edge.required)
        .bind(serial)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

pub(super) fn is_same(approved: &ComponentEdge, bound: &BoundEdge) -> bool {
    approved.consumer == bound.consumer
        && approved.consumer_digest == bound.consumer_digest
        && approved.interface == bound.interface
        && approved.provider == bound.provider
        && approved.provider_digest == bound.provider_digest
}

impl Plugins {
    pub async fn component_revision(&self, scope: &str) -> crate::Result<i64> {
        let revision: Option<i64> =
            sqlx::query_scalar("SELECT revision FROM plugin_component_scopes WHERE scope = $1")
                .bind(scope)
                .fetch_optional(&self.db)
                .await?;
        Ok(revision.unwrap_or(0))
    }

    pub async fn active_component_generation(
        &self,
        scope: &str,
    ) -> crate::Result<Option<Generation>> {
        let mut tx = self
            .db
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .await?;
        let state: Option<ScopeState> = sqlx::query_as(
            "SELECT revision, active_generation FROM plugin_component_scopes WHERE scope = $1",
        )
        .bind(scope)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(state) = state else {
            return Ok(None);
        };
        let loaded = load_graph(&mut tx, scope, state.active_generation).await?;
        tx.commit().await?;
        Ok(loaded.map(|(rollback_of, graph)| Generation {
            scope: scope.to_owned(),
            generation: state.active_generation,
            revision: state.revision,
            rollback_of,
            graph,
        }))
    }
}
