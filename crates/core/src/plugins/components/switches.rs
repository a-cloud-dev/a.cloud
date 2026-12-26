use acloud_people::{Administrator, By};
use serde_json::json;
use sqlx::PgConnection;

use acloud_base::rights::commit_rights;

use super::super::Installer;
use super::activation::{Activation, Cutover, Switch, apply};
use super::artifacts::set_desired_on;
use super::audit::record;
use super::error::ComponentError;
use super::generations::{ScopeState, load_graph, lock_scope};
use super::resolve::{ArtifactRef, Graph};

const SERVING: &str = include_str!("../../../sql/plugins/component_serving_scopes.sql");

struct Served {
    scope: String,
    state: ScopeState,
    graph: Graph,
}

impl Installer {
    pub async fn turn_on(&self, plugin: &str, by: &By<'_>) -> Result<(), ComponentError> {
        let mut tx = self.db.begin().await?;
        let by = by.administering(&mut tx).await?;
        let served = serving(&mut tx, plugin).await?;
        set_desired_on(&mut tx, plugin, true, by).await?;
        for found in served {
            let artifacts = found.graph.order.clone();
            reactivate(&mut tx, found, &artifacts, by).await?;
        }
        commit_rights(tx).await?;
        Ok(())
    }

    pub async fn uninstall(&self, plugin: &str, by: &By<'_>) -> Result<(), ComponentError> {
        let mut tx = self.db.begin().await?;
        let by = by.administering(&mut tx).await?;
        let served = serving(&mut tx, plugin).await?;
        refuse_running(&mut tx, plugin).await?;
        for found in served {
            refuse_needed(&found.graph, plugin)?;
            let remaining: Vec<ArtifactRef> = found
                .graph
                .order
                .iter()
                .filter(|member| member.plugin != plugin)
                .cloned()
                .collect();
            reactivate(&mut tx, found, &remaining, by).await?;
        }
        remove(&mut tx, plugin).await?;
        record(&mut tx, by, "component.uninstall", plugin, json!({})).await?;
        commit_rights(tx).await?;
        Ok(())
    }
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
    by: Administrator,
) -> Result<(), ComponentError> {
    let Served { scope, state, .. } = served;
    let activation = Activation {
        scope: &scope,
        artifacts,
        expected_revision: state.revision,
        cutover: Cutover::Drain,
    };
    let switch = Switch {
        state,
        activation,
        by,
        restored: None,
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
    .ok_or(crate::Error::NotFound)?;
    if is_on {
        return Err(crate::Error::invalid("plugin", "switch it off before removing it").into());
    }
    Ok(())
}

fn refuse_needed(graph: &Graph, plugin: &str) -> Result<(), ComponentError> {
    match graph
        .edges
        .iter()
        .find(|edge| edge.provider == plugin && edge.required)
    {
        Some(edge) => {
            Err(crate::Error::invalid("plugin", format!("{} still needs it", edge.consumer)).into())
        }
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
        .bind(crate::secret::unix_now())
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM plugins WHERE id = $1")
        .bind(plugin)
        .execute(tx)
        .await?;
    Ok(())
}
