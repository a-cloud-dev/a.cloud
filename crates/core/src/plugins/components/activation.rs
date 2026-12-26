use serde_json::json;
use sqlx::PgConnection;

use acloud_base::rights::commit_rights;

use super::super::Plugins;
use super::audit::record;
use super::check_scope;
use super::earlier::keep_replaced;
use super::error::ComponentError;
use super::generations::{
    Generation, KEPT_EARLIER_GENERATIONS, ScopeState, insert_generation, is_same, load_candidates,
    load_graph, lock_artifacts, lock_scope,
};
use super::held::Held;
use super::refusals;
use super::resolve::{ArtifactRef, Graph, ResolveError, resolve_keeping};
use super::subscriptions::{ComponentSubscription, declared_subscriptions};

const REVOKE_EDGES: &str = include_str!("../../../sql/plugins/revoke_component_edges.sql");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cutover {
    #[default]
    Drain,
    Revoke,
}

#[derive(Clone, Copy)]
pub struct Activation<'a> {
    pub scope: &'a str,
    pub artifacts: &'a [ArtifactRef],
    pub expected_revision: i64,
    pub cutover: Cutover,
    pub actor: Option<i64>,
}

#[derive(Clone, Copy)]
pub struct Rollback<'a> {
    pub scope: &'a str,
    pub generation: i64,
    pub expected_revision: i64,
    pub cutover: Cutover,
    pub actor: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentPlan {
    pub revision: i64,
    pub graph: Graph,
    pub subscriptions: Vec<ComponentSubscription>,
}

pub(super) struct Switch<'a> {
    pub(super) state: ScopeState,
    pub(super) activation: Activation<'a>,
    pub(super) restored: Option<(i64, &'a Graph)>,
}

impl Plugins {
    pub async fn plan_component_generation(
        &self,
        scope: &str,
        artifacts: &[ArtifactRef],
    ) -> Result<ComponentPlan, ComponentError> {
        check_scope(scope)?;
        let revision = self.component_revision(scope).await?;
        let active = self.active_component_number(scope).await?.unwrap_or(0);
        let mut connection = self.db.acquire().await?;
        let held = Held::load(&mut connection, scope, active).await?;
        let found = load_candidates(&mut connection, scope, artifacts).await?;
        let approved: Vec<_> = found.approvals.into_iter().map(|(edge, _)| edge).collect();
        let refused = refusals::load(&mut connection, scope).await?;
        let graph = resolve_keeping(&found.components, &approved, &held, &refused)?;
        let subscriptions = declared_subscriptions(&mut connection, scope, artifacts).await?;
        Ok(ComponentPlan {
            revision,
            graph,
            subscriptions,
        })
    }

    pub async fn activate_component_generation(
        &self,
        activation: &Activation<'_>,
    ) -> Result<Generation, ComponentError> {
        check_scope(activation.scope)?;
        let mut tx = self.db.begin().await?;
        let state = lock_expected(&mut tx, activation.scope, activation.expected_revision).await?;
        require_still_admin(&mut tx, activation.actor).await?;
        let switch = Switch {
            state,
            activation: *activation,
            restored: None,
        };
        let generation = apply(&mut tx, switch).await?;
        commit_rights(tx).await?;
        Ok(generation)
    }

    pub async fn rollback_component_generation(
        &self,
        rollback: &Rollback<'_>,
    ) -> Result<Generation, ComponentError> {
        check_scope(rollback.scope)?;
        let mut tx = self.db.begin().await?;
        let state = lock_expected(&mut tx, rollback.scope, rollback.expected_revision).await?;
        require_still_admin(&mut tx, rollback.actor).await?;
        let (_, target) = load_graph(&mut tx, rollback.scope, rollback.generation)
            .await?
            .ok_or(ComponentError::UnknownGeneration {
                generation: rollback.generation,
            })?;
        let activation = Activation {
            scope: rollback.scope,
            artifacts: &target.order,
            expected_revision: rollback.expected_revision,
            cutover: rollback.cutover,
            actor: rollback.actor,
        };
        let switch = Switch {
            state,
            activation,
            restored: Some((rollback.generation, &target)),
        };
        let generation = apply(&mut tx, switch).await?;
        commit_rights(tx).await?;
        Ok(generation)
    }
}

pub(super) async fn lock_expected(
    tx: &mut PgConnection,
    scope: &str,
    expected: i64,
) -> Result<ScopeState, ComponentError> {
    let state = lock_scope(tx, scope).await?;
    if state.revision != expected {
        return Err(ComponentError::Conflict {
            expected,
            actual: state.revision,
        });
    }
    Ok(state)
}

pub(super) async fn apply(
    tx: &mut PgConnection,
    switch: Switch<'_>,
) -> Result<Generation, ComponentError> {
    let Switch {
        state,
        activation,
        restored,
    } = switch;
    let held = Held::load(tx, activation.scope, state.active_generation).await?;
    lock_artifacts(tx, activation.artifacts).await?;
    let found = load_candidates(tx, activation.scope, activation.artifacts).await?;
    let approved: Vec<_> = found
        .approvals
        .iter()
        .map(|(edge, _)| edge)
        .filter(|edge| {
            restored.is_none_or(|(_, target)| target.edges.iter().any(|e| is_same(edge, e)))
        })
        .cloned()
        .collect();
    let refused = refusals::load(tx, activation.scope).await?;
    let graph = resolve_keeping(&found.components, &approved, &held, &refused)?;
    if let Some((_, target)) = restored {
        require_every_edge(target, &graph)?;
    }
    let generation = Generation {
        scope: activation.scope.to_owned(),
        generation: state.active_generation + 1,
        revision: state.revision + 1,
        rollback_of: restored.map(|(number, _)| number),
        graph,
    };
    insert_generation(tx, &generation, &found, activation.actor).await?;
    point_at(tx, &generation, activation).await?;
    Ok(generation)
}

pub(super) async fn require_still_admin(
    tx: &mut PgConnection,
    actor: Option<i64>,
) -> Result<(), ComponentError> {
    let Some(actor) = actor else {
        return Ok(());
    };
    let found: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM users WHERE id = $1 AND is_admin AND NOT is_disabled FOR SHARE",
    )
    .bind(actor)
    .fetch_optional(tx)
    .await
    .map_err(crate::Error::from)?;
    found
        .map(drop)
        .ok_or(ComponentError::Core(crate::Error::Forbidden))
}

fn require_every_edge(target: &Graph, resolved: &Graph) -> Result<(), ResolveError> {
    match target.edges.iter().find(|e| !resolved.edges.contains(e)) {
        Some(gone) => Err(ResolveError::UnapprovedEdge {
            consumer: gone.consumer.clone(),
            interface: gone.interface.clone(),
            provider: gone.provider.clone(),
        }),
        None => Ok(()),
    }
}

async fn point_at(
    tx: &mut PgConnection,
    generation: &Generation,
    activation: Activation<'_>,
) -> crate::Result<()> {
    let scope = generation.scope.as_str();
    let number = generation.generation;
    if activation.cutover == Cutover::Revoke {
        let revoked = sqlx::query(REVOKE_EDGES)
            .bind(scope)
            .bind(number)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        if revoked != 0 {
            let details = json!({"generation": number, "edges": revoked});
            record(
                tx,
                activation.actor,
                "component.revoke_edge",
                scope,
                details,
            )
            .await?;
        }
    }
    sqlx::query(
        "UPDATE plugin_component_scopes SET revision = $2, active_generation = $3
         WHERE scope = $1",
    )
    .bind(scope)
    .bind(generation.revision)
    .bind(number)
    .execute(&mut *tx)
    .await?;
    keep_replaced(tx, generation).await?;
    let kept = i64::try_from(KEPT_EARLIER_GENERATIONS).unwrap_or(i64::MAX);
    sqlx::query("DELETE FROM plugin_component_generations WHERE scope = $1 AND generation < $2")
        .bind(scope)
        .bind(number.saturating_sub(kept))
        .execute(&mut *tx)
        .await?;
    let (action, details) = match generation.rollback_of {
        Some(of) => (
            "component.rollback",
            json!({"generation": number, "rollback_of": of}),
        ),
        None => ("component.activate", json!({"generation": number})),
    };
    record(tx, activation.actor, action, scope, details).await
}
