use acloud_people::{Administrator, By};
use sqlx::PgConnection;

use acloud_base::rights::commit_rights;

use super::super::Installer;
use super::super::artwork::replace_app_artwork;
use super::super::model::PluginArtwork;
use super::activation::{Activation, ComponentPlan, Cutover, Switch, apply, lock_expected};
use super::approvals::approve_on;
use super::artifacts::{ComponentStaging, set_desired_on, stage_on};
use super::check_scope;
use super::error::ComponentError;
use super::generations::{Candidates, Generation, load_candidates, load_graph, lock_scope};
use super::grants::{ComponentGrant, grant_on, is_known_capability};
use super::held::Held;
use super::page::{ComponentPage, store_page};
use super::refusals::{self, ComponentRefusals};
use super::resolve::{
    ArtifactRef, ComponentCandidate, ComponentEdge, ResolveError, resolve_keeping,
};
use super::subscriptions::{ComponentSubscription, declared_subscriptions, replace_on};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestedCapability<'a> {
    pub capability: &'a str,
    pub resource: Option<&'a str>,
}

#[derive(Clone, Copy)]
pub struct ComponentInstall<'a> {
    pub scope: &'a str,
    pub staging: ComponentStaging<'a>,
    pub capabilities: &'a [RequestedCapability<'a>],
    pub connections: &'a [ComponentEdge],
    pub subscriptions: Option<&'a [ComponentSubscription]>,
    pub artwork: Option<&'a [PluginArtwork]>,
    pub page: Option<&'a ComponentPage>,
    pub expected_revision: i64,
    pub cutover: Cutover,
    pub turn_on: bool,
}

impl ComponentInstall<'_> {
    fn artifact(&self) -> ArtifactRef {
        ArtifactRef::new(
            self.staging.artifact.plugin_id,
            self.staging.artifact.digest,
        )
    }

    fn check(&self) -> Result<(), ComponentError> {
        check_scope(self.scope)?;
        if let Some(unknown) = self
            .capabilities
            .iter()
            .find(|wanted| !is_known_capability(wanted.capability))
        {
            return Err(ComponentError::UnsupportedCapability {
                capability: unknown.capability.to_owned(),
            });
        }
        let own = self.artifact();
        let is_own = |plugin: &str, digest: &str| plugin == own.plugin && digest == own.digest;
        let hears_own = |one: &ComponentSubscription| {
            is_own(&one.consumer, &one.consumer_digest) || one.source == own.plugin
        };
        if self.connections.iter().all(|edge| {
            is_own(&edge.consumer, &edge.consumer_digest)
                || is_own(&edge.provider, &edge.provider_digest)
        }) && self.subscriptions.unwrap_or_default().iter().all(hears_own)
        {
            Ok(())
        } else {
            Err(ComponentError::NotDeclared)
        }
    }

    fn candidate(&self, is_trusted: bool, is_on: bool) -> ComponentCandidate {
        ComponentCandidate {
            artifact: self.artifact(),
            trusted: is_trusted,
            enabled: is_on,
            imports: self.staging.imports.to_vec(),
            exports: self.staging.exports.to_vec(),
        }
    }
}

impl Installer {
    pub async fn plan(
        &self,
        install: &ComponentInstall<'_>,
        by: &By<'_>,
    ) -> Result<ComponentPlan, ComponentError> {
        install.check()?;
        let is_trusted = self.trusts(install.staging.artifact.authority).await?;
        let mut tx = acloud_base::transactions::begin(&self.db).await?;
        let by = by.administering(&mut tx).await?;
        let state = lock_expected(&mut tx, install.scope, install.expected_revision).await?;
        let others = other_members(
            &mut tx,
            install.scope,
            state.active_generation,
            install.staging.artifact.plugin_id,
        )
        .await?;
        let Candidates {
            mut components,
            approvals,
            ..
        } = load_candidates(&mut tx, install.scope, &others).await?;
        let is_on = stays_on(&mut tx, install).await?;
        components.push(install.candidate(is_trusted, is_on));
        let held = Held::load(&mut tx, install.scope, state.active_generation).await?;
        if let Some(edge) = held.refused(install.connections, &components) {
            return Err(ResolveError::DisabledPlugin {
                plugin: edge.provider.clone(),
            }
            .into());
        }
        let mut approved: Vec<_> = approvals.into_iter().map(|(edge, _)| edge).collect();
        approved.extend_from_slice(install.connections);
        let refused = refusals::load(&mut tx, install.scope).await?;
        let graph = resolve_keeping(&components, &approved, &held, &refused)?;
        admit(&mut tx, &install.staging, by).await?;
        let subscriptions = declared_subscriptions(&mut tx, install.scope, &graph.order).await?;
        Ok(ComponentPlan {
            revision: state.revision,
            graph,
            subscriptions,
        })
    }

    pub async fn preview_subscriptions(
        &self,
        scope: &str,
        staging: &ComponentStaging<'_>,
        by: &By<'_>,
    ) -> Result<Vec<ComponentSubscription>, ComponentError> {
        check_scope(scope)?;
        let mut tx = acloud_base::transactions::begin(&self.db).await?;
        let by = by.administering(&mut tx).await?;
        let active = lock_scope(&mut tx, scope).await?.active_generation;
        let plugin = staging.artifact.plugin_id;
        let mut members = other_members(&mut tx, scope, active, plugin).await?;
        members.push(ArtifactRef::new(plugin, staging.artifact.digest));
        admit(&mut tx, staging, by).await?;
        let found = declared_subscriptions(&mut tx, scope, &members).await?;
        tx.rollback().await.map_err(crate::Error::from)?;
        Ok(found)
    }

    pub async fn install(
        &self,
        install: &ComponentInstall<'_>,
        planned: &ComponentPlan,
        by: &By<'_>,
    ) -> Result<Generation, ComponentError> {
        install.check()?;
        let mut tx = acloud_base::transactions::begin(&self.db).await?;
        let by = by.administering(&mut tx).await?;
        let state = lock_expected(&mut tx, install.scope, install.expected_revision).await?;
        let is_on = stays_on(&mut tx, install).await?;
        admit(&mut tx, &install.staging, by).await?;
        set_desired_on(&mut tx, install.staging.artifact.plugin_id, is_on, by).await?;
        let refused = refusals::load(&mut tx, install.scope).await?;
        replace_grants(&mut tx, install, &refused, by).await?;
        replace_approvals(&mut tx, install, &refused, by).await?;
        store_parts(&mut tx, install, &refused, by).await?;
        let switch = Switch {
            state,
            activation: Activation {
                scope: install.scope,
                artifacts: &planned.graph.order,
                expected_revision: install.expected_revision,
                cutover: install.cutover,
            },
            by,
            restored: None,
        };
        let generation = apply(&mut tx, switch).await?;
        if generation.graph != planned.graph {
            return Err(ComponentError::Conflict {
                expected: install.expected_revision,
                actual: generation.revision,
            });
        }
        commit_rights(tx).await?;
        Ok(generation)
    }
}

async fn other_members(
    tx: &mut PgConnection,
    scope: &str,
    active: i64,
    installing: &str,
) -> Result<Vec<ArtifactRef>, ComponentError> {
    let graph = load_graph(tx, scope, active).await?;
    Ok(graph
        .into_iter()
        .flat_map(|(_, graph)| graph.order)
        .filter(|member| member.plugin != installing)
        .collect())
}

async fn stays_on(
    tx: &mut PgConnection,
    install: &ComponentInstall<'_>,
) -> Result<bool, ComponentError> {
    if install.turn_on {
        return Ok(true);
    }
    let found: Option<bool> =
        sqlx::query_scalar("SELECT enabled AND status = 'active' FROM plugins WHERE id = $1")
            .bind(install.staging.artifact.plugin_id)
            .fetch_optional(tx)
            .await?;
    Ok(found.unwrap_or(true))
}

async fn admit(
    tx: &mut PgConnection,
    staging: &ComponentStaging<'_>,
    by: Administrator,
) -> Result<(), ComponentError> {
    let artifact = staging.artifact;
    let staged_by: Option<String> = sqlx::query_scalar(
        "SELECT authority FROM plugin_component_artifacts WHERE plugin_id = $1 AND digest = $2",
    )
    .bind(artifact.plugin_id)
    .bind(artifact.digest)
    .fetch_optional(&mut *tx)
    .await?;
    let is_admitted = match staged_by {
        Some(authority) => authority == artifact.authority,
        None if version_is_taken(tx, staging).await? => false,
        None => stage_on(tx, staging, by).await?,
    };
    if !is_admitted {
        return Err(ComponentError::AdmissionRefused);
    }
    sqlx::query(
        "UPDATE plugins SET version = $2, manifest_json = $3, source_registry_id = $4,
             installed_by = $5
         WHERE id = $1 AND runtime = 'component'",
    )
    .bind(artifact.plugin_id)
    .bind(artifact.version)
    .bind(staging.manifest)
    .bind(staging.registry_id)
    .bind(by.id())
    .execute(&mut *tx)
    .await?;
    Ok(())
}

async fn version_is_taken(
    tx: &mut PgConnection,
    staging: &ComponentStaging<'_>,
) -> Result<bool, ComponentError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM plugin_component_artifacts
         WHERE plugin_id = $1 AND version = $2)",
    )
    .bind(staging.artifact.plugin_id)
    .bind(staging.artifact.version)
    .fetch_one(tx)
    .await?)
}

async fn store_parts(
    tx: &mut PgConnection,
    install: &ComponentInstall<'_>,
    refused: &ComponentRefusals,
    by: Administrator,
) -> Result<(), ComponentError> {
    let artifact = install.staging.artifact;
    if let Some(page) = install.page {
        store_page(tx, artifact.plugin_id, artifact.digest, page).await?;
    }
    if let Some(wanted) = install.subscriptions {
        let kept: Vec<_> = wanted
            .iter()
            .filter(|one| !refused.event(&one.consumer, &one.source, &one.name))
            .cloned()
            .collect();
        replace_on(tx, install.scope, &install.artifact(), &kept, by).await?;
    }
    if let Some(artwork) = install.artwork {
        replace_app_artwork(tx, artifact.plugin_id, artwork).await?;
    }
    Ok(())
}

async fn replace_grants(
    tx: &mut PgConnection,
    install: &ComponentInstall<'_>,
    refused: &ComponentRefusals,
    by: Administrator,
) -> Result<(), ComponentError> {
    let artifact = install.staging.artifact;
    sqlx::query("DELETE FROM plugin_component_grants WHERE scope = $1 AND plugin_id = $2")
        .bind(install.scope)
        .bind(artifact.plugin_id)
        .execute(&mut *tx)
        .await?;
    let allowed = install.capabilities.iter().filter(|wanted| {
        !refused.permission(artifact.plugin_id, wanted.capability, wanted.resource)
    });
    for wanted in allowed {
        let grant = ComponentGrant {
            scope: install.scope,
            plugin: artifact.plugin_id,
            capability: wanted.capability,
            resource: wanted.resource,
        };
        grant_on(tx, &grant, artifact.digest, by).await?;
    }
    Ok(())
}

async fn replace_approvals(
    tx: &mut PgConnection,
    install: &ComponentInstall<'_>,
    refused: &ComponentRefusals,
    by: Administrator,
) -> Result<(), ComponentError> {
    let artifact = install.staging.artifact;
    sqlx::query(
        "DELETE FROM plugin_component_approvals WHERE scope = $1
         AND ((consumer, consumer_digest) = ($2, $3) OR (provider, provider_digest) = ($2, $3))",
    )
    .bind(install.scope)
    .bind(artifact.plugin_id)
    .bind(artifact.digest)
    .execute(&mut *tx)
    .await?;
    let allowed = install
        .connections
        .iter()
        .filter(|edge| !refused.connection(&edge.consumer, &edge.interface, &edge.provider));
    for edge in allowed {
        approve_on(tx, install.scope, edge, by).await?;
    }
    Ok(())
}
