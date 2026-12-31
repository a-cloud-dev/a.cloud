use acloud_people::{Administrator, By};
use serde_json::json;
use sqlx::PgConnection;

use acloud_base::{Db, Tx};

use super::check_scope;
use super::door::{Entered, enter_everything, look};
use super::earlier::keep_replaced;
use super::error::ComponentError;
use super::generations::{
    Generation, KEPT_EARLIER_GENERATIONS, ScopeState, insert_generation, is_same, load_candidates,
    load_graph, lock_artifacts, lock_scope,
};
use super::going_back::require_known_switch;
use super::held::Held;
use super::resolve::{ArtifactRef, Graph, ResolveError, resolve_keeping};
use super::serving::{Standing, standing};
use super::subscriptions::{ComponentSubscription, subscriptions};
use super::versions::went_live;
use super::withdrawals::refuse_new;
use acloud_rights::audit::record_by;
use acloud_rights::refusals;

const REVOKE_EDGES: &str = include_str!("../sql/revoke_component_edges.sql");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cutover {
    #[default]
    Drain,
    Revoke,
}

#[derive(Clone, Copy)]
pub enum To<'a> {
    Releases(&'a [ArtifactRef]),
    Generation(i64),
}

#[derive(Clone, Copy)]
pub enum Expected {
    Revision(i64),
    Current,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentPlan {
    pub revision: i64,
    pub graph: Graph,
    pub subscriptions: Vec<ComponentSubscription>,
}

pub(super) struct Switch<'a> {
    pub(super) scope: &'a str,
    pub(super) state: ScopeState,
    pub(super) artifacts: &'a [ArtifactRef],
    pub(super) restored: Option<(i64, &'a Graph)>,
    pub(super) cutover: Cutover,
    pub(super) entered: &'a Entered<'a>,
}

pub async fn plan_switch(
    db: &Db,
    scope: &str,
    artifacts: &[ArtifactRef],
    by: &By<'_>,
) -> Result<ComponentPlan, ComponentError> {
    check_scope(scope)?;
    let mut tx = db.begin();
    let c = tx.conn().await?;
    look(c, by).await?;
    let Standing { revision, active } = standing(c, scope).await?;
    let active = active.unwrap_or(0);
    let held = Held::load(c, scope, active).await?;
    let found = load_candidates(c, scope, artifacts).await?;
    let approved: Vec<_> = found.approvals.into_iter().map(|(edge, _)| edge).collect();
    let refused = refusals(c, scope).await?;
    let graph = resolve_keeping(&found.components, &approved, &held, &refused)?;
    let subscriptions = subscriptions(c, scope, artifacts).await?;
    Ok(ComponentPlan {
        revision,
        graph,
        subscriptions,
    })
}

pub async fn switch(
    tx: &mut Tx,
    scope: &str,
    to: To<'_>,
    expected: Expected,
    cutover: Cutover,
    by: &By<'_>,
) -> Result<Generation, ComponentError> {
    check_scope(scope)?;
    let connection = tx.conn().await?;
    let entered = &enter_everything(connection, by).await?;
    let state = lock_expected(connection, scope, expected).await?;
    let (artifacts, earlier);
    let restored = match to {
        To::Releases(chosen) => {
            artifacts = chosen;
            None
        }
        To::Generation(number) => {
            earlier = found_earlier(connection, scope, number).await?;
            artifacts = &earlier.order;
            Some((number, &earlier))
        }
    };
    let switch = Switch {
        scope,
        state,
        artifacts,
        restored,
        cutover,
        entered,
    };
    apply(connection, switch).await
}

async fn found_earlier(
    connection: &mut PgConnection,
    scope: &str,
    generation: i64,
) -> Result<Graph, ComponentError> {
    load_graph(connection, scope, generation)
        .await?
        .map(|(_, graph)| graph)
        .ok_or(ComponentError::UnknownGeneration { generation })
}

pub(super) async fn lock_expected(
    tx: &mut PgConnection,
    scope: &str,
    expected: Expected,
) -> Result<ScopeState, ComponentError> {
    let state = lock_scope(tx, scope).await?;
    match expected {
        Expected::Revision(expected) if expected != state.revision => {
            Err(ComponentError::Conflict {
                expected,
                actual: state.revision,
            })
        }
        Expected::Revision(_) | Expected::Current => Ok(state),
    }
}

pub(super) async fn apply(
    tx: &mut PgConnection,
    switch: Switch<'_>,
) -> Result<Generation, ComponentError> {
    let Switch {
        scope,
        state,
        artifacts,
        restored,
        cutover,
        entered,
    } = switch;
    let before = load_graph(tx, scope, state.active_generation).await?;
    let before = before.map(|(_, graph)| graph);
    let held = Held::of(before.as_ref());
    lock_artifacts(tx, artifacts).await?;
    refuse_new(tx, scope, artifacts).await?;
    let found = load_candidates(tx, scope, artifacts).await?;
    let approved: Vec<_> = found
        .approvals
        .iter()
        .map(|(edge, _)| edge)
        .filter(|edge| {
            restored.is_none_or(|(_, target)| target.edges.iter().any(|e| is_same(edge, e)))
        })
        .cloned()
        .collect();
    let refused = refusals(tx, scope).await?;
    let graph = resolve_keeping(&found.components, &approved, &held, &refused)?;
    if let Some((_, target)) = restored {
        require_every_edge(target, &graph)?;
    }
    entered
        .require_others_unchanged(tx, before.as_ref(), &graph, &refused)
        .await?;
    require_known_switch(tx, scope, (before.as_ref(), &graph), &refused, entered).await?;
    let generation = Generation {
        scope: scope.to_owned(),
        generation: state.active_generation + 1,
        revision: state.revision + 1,
        rollback_of: restored.map(|(number, _)| number),
        graph,
    };
    insert_generation(tx, &generation, &found, entered.by).await?;
    point_at(tx, &generation, cutover, entered.by).await?;
    Ok(generation)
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
    cutover: Cutover,
    by: Administrator<'_>,
) -> acloud_base::Result<()> {
    let scope = generation.scope.as_str();
    let number = generation.generation;
    if cutover == Cutover::Revoke {
        let revoked = sqlx::query(REVOKE_EDGES)
            .bind(scope)
            .bind(number)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        if revoked != 0 {
            let details = json!({"generation": number, "edges": revoked});
            record_by(tx, by, "component.revoke_edge", scope, details).await?;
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
    went_live(tx, generation).await?;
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
    record_by(tx, by, action, scope, details).await
}
