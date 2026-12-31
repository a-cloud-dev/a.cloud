use acloud_people::By;
use serde_json::json;
use sqlx::PgConnection;

use acloud_base::Tx;

use super::DEFAULT_COMPONENT_SCOPE;
use super::artifacts::set_desired_on;
use super::door::{Entered, enter};
use super::error::ComponentError;
use super::generations::{ScopeState, load_graph, lock_scope};
use super::resolve::{ArtifactRef, Graph};
use super::switch::{Cutover, Switch, apply};
use super::withdrawals::refuse_start;
use acloud_rights::audit::record_by;

const SERVING: &str = include_str!("../sql/component_serving_scopes.sql");

struct Served {
    scope: String,
    state: ScopeState,
    graph: Graph,
}

pub async fn turn(
    tx: &mut Tx,
    plugin: &str,
    is_on: bool,
    by: &By<'_>,
) -> Result<(), ComponentError> {
    let connection = tx.conn().await?;
    let entered = enter(connection, plugin, by).await?;
    if !is_on {
        set_desired_on(connection, plugin, false, entered.by).await?;
        return Ok(());
    }
    lock_scope(connection, DEFAULT_COMPONENT_SCOPE).await?;
    refuse_start(connection, plugin).await?;
    let served = serving(connection, plugin).await?;
    if !set_desired_on(connection, plugin, true, entered.by).await? {
        return Ok(());
    }
    for found in served {
        let artifacts = found.graph.order.clone();
        reactivate(connection, found, &artifacts, &entered).await?;
    }
    Ok(())
}

pub async fn uninstall(tx: &mut Tx, plugin: &str, by: &By<'_>) -> Result<(), ComponentError> {
    let connection = tx.conn().await?;
    let entered = enter(connection, plugin, by).await?;
    let served = serving(connection, plugin).await?;
    refuse_running(connection, plugin).await?;
    for found in served {
        refuse_needed(&found.graph, plugin)?;
        let remaining: Vec<ArtifactRef> = found
            .graph
            .order
            .iter()
            .filter(|member| member.plugin != plugin)
            .cloned()
            .collect();
        reactivate(connection, found, &remaining, &entered).await?;
    }
    take_away(connection, plugin, &entered).await
}

pub(super) async fn take_away(
    c: &mut PgConnection,
    plugin: &str,
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    remove(c, plugin).await?;
    record_by(c, entered.by, "component.uninstall", plugin, json!({})).await?;
    Ok(())
}

async fn serving(tx: &mut PgConnection, plugin: &str) -> Result<Vec<Served>, ComponentError> {
    let scopes: Vec<String> = sqlx::query_scalar(SERVING)
        .bind(plugin)
        .fetch_all(&mut *tx)
        .await?;
    let mut served = Vec::with_capacity(scopes.len());
    for scope in scopes {
        let state = lock_scope(tx, &scope).await?;
        let loaded = load_graph(tx, &scope, state.active_generation).await?;
        if let Some((_, graph)) = loaded {
            served.push(Served {
                scope,
                state,
                graph,
            });
        }
    }
    Ok(served)
}

async fn reactivate(
    tx: &mut PgConnection,
    served: Served,
    artifacts: &[ArtifactRef],
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    let Served { scope, state, .. } = served;
    let switch = Switch {
        scope: &scope,
        state,
        artifacts,
        restored: None,
        cutover: Cutover::Drain,
        entered,
    };
    apply(tx, switch).await?;
    Ok(())
}

async fn refuse_running(tx: &mut PgConnection, plugin: &str) -> Result<(), ComponentError> {
    let is_on: bool = sqlx::query_scalar(
        "SELECT enabled FROM plugins WHERE id = $1 AND runtime = 'component' FOR UPDATE",
    )
    .bind(plugin)
    .fetch_optional(tx)
    .await?
    .ok_or(acloud_base::Error::NotFound)?;
    if is_on {
        return Err(
            acloud_base::Error::invalid("plugin", "switch it off before removing it").into(),
        );
    }
    Ok(())
}

fn refuse_needed(graph: &Graph, plugin: &str) -> Result<(), ComponentError> {
    match graph
        .edges
        .iter()
        .find(|edge| edge.provider == plugin && edge.required)
    {
        Some(edge) => Err(acloud_base::Error::invalid(
            "plugin",
            format!("{} still needs it", edge.consumer),
        )
        .into()),
        None => Ok(()),
    }
}

async fn remove(tx: &mut PgConnection, plugin: &str) -> Result<(), ComponentError> {
    sqlx::query(
        "DELETE FROM plugin_component_generations g WHERE EXISTS (
             SELECT 1 FROM plugin_component_members m
             WHERE (m.scope, m.generation) = (g.scope, g.generation) AND m.plugin_id = $1)",
    )
    .bind(plugin)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE plugin_data_owners SET removed_at = $2 WHERE plugin_id = $1")
        .bind(plugin)
        .bind(acloud_base::secret::unix_now())
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM plugins WHERE id = $1")
        .bind(plugin)
        .execute(tx)
        .await?;
    Ok(())
}
