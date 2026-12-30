use acloud_base::{Db, Tx};
use acloud_people::By;
use sqlx::PgConnection;

use super::artifacts::{ComponentStaging, Returned, set_desired_on, stage_on};
use super::artwork::replace_app_artwork;
use super::check_scope;
use super::door::{Entered, enter};
use super::error::ComponentError;
use super::generations::{Candidates, Generation, load_candidates, load_graph, lock_scope};
use super::held::Held;
use super::inventory::{approved, granted};
use super::model::PluginArtwork;
use super::pages::{ComponentPage, store_page};
use super::permit::{ComponentGrant, connect_on, grant_on};
use super::reach::require_known_reach;
use super::resolve::{
    ArtifactRef, ComponentCandidate, ComponentEdge, ResolveError, resolve_keeping,
};
use super::subscriptions::{ComponentSubscription, replace_on, subscriptions};
use super::switch::{ComponentPlan, Cutover, Expected, Switch, apply, lock_expected};
use super::trust::trusts;
use acloud_rights::{Refusals, clear_connections, clear_grants, is_known_capability, refusals};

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

pub async fn plan(
    db: &Db,
    install: &ComponentInstall<'_>,
    by: &By<'_>,
) -> Result<ComponentPlan, ComponentError> {
    install.check()?;
    let mut tx = db.begin();
    let c = tx.conn().await?;
    let entered = enter(c, install.staging.artifact.plugin_id, by).await?;
    let is_trusted = trusts(c, install.staging.artifact.authority).await?;
    let state = lock_expected(
        c,
        install.scope,
        Expected::Revision(install.expected_revision),
    )
    .await?;
    let others = other_members(
        c,
        install.scope,
        state.active_generation,
        install.staging.artifact.plugin_id,
    )
    .await?;
    let Candidates {
        mut components,
        approvals,
        ..
    } = load_candidates(c, install.scope, &others).await?;
    let is_on = stays_on(c, install).await?;
    components.push(install.candidate(is_trusted, is_on));
    let held = Held::load(c, install.scope, state.active_generation).await?;
    if let Some(edge) = held.refused(install.connections, &components) {
        return Err(ResolveError::DisabledPlugin {
            plugin: edge.provider.clone(),
        }
        .into());
    }
    let mut allowed: Vec<_> = approvals.into_iter().map(|(edge, _)| edge).collect();
    allowed.extend_from_slice(install.connections);
    let refused = refused_for(c, install, &entered).await?;
    let graph = resolve_keeping(&components, &allowed, &held, &refused)?;
    drop(admit(c, &install.staging, &entered).await?);
    let subscriptions = subscriptions(c, install.scope, &graph.order).await?;
    Ok(ComponentPlan {
        revision: state.revision,
        graph,
        subscriptions,
    })
}

pub async fn preview(
    db: &Db,
    scope: &str,
    staging: &ComponentStaging<'_>,
    by: &By<'_>,
) -> Result<Vec<ComponentSubscription>, ComponentError> {
    check_scope(scope)?;
    let mut tx = db.begin();
    let c = tx.conn().await?;
    let entered = enter(c, staging.artifact.plugin_id, by).await?;
    let active = lock_scope(c, scope).await?.active_generation;
    let plugin = staging.artifact.plugin_id;
    let mut members = other_members(c, scope, active, plugin).await?;
    members.push(ArtifactRef::new(plugin, staging.artifact.digest));
    drop(admit(c, staging, &entered).await?);
    Ok(subscriptions(c, scope, &members).await?)
}

pub async fn install(
    tx: &mut Tx,
    install: &ComponentInstall<'_>,
    planned: &ComponentPlan,
    by: &By<'_>,
) -> Result<(Generation, Returned), ComponentError> {
    install.check()?;
    let c = tx.conn().await?;
    let entered = enter(c, install.staging.artifact.plugin_id, by).await?;
    let state = lock_expected(
        c,
        install.scope,
        Expected::Revision(install.expected_revision),
    )
    .await?;
    let is_on = stays_on(c, install).await?;
    let returned = admit(c, &install.staging, &entered).await?;
    set_desired_on(c, install.staging.artifact.plugin_id, is_on, entered.by).await?;
    let known = Known::load(c, install.scope, state.active_generation).await?;
    let refused = refused_for(c, install, &entered).await?;
    replace_grants(c, install, (&refused, &known), &entered).await?;
    replace_approvals(c, install, (&refused, &known), &entered).await?;
    store_parts(c, install, (&refused, &known), &entered).await?;
    let switch = Switch {
        scope: install.scope,
        state,
        artifacts: &planned.graph.order,
        restored: None,
        cutover: install.cutover,
        entered: &entered,
    };
    let generation = apply(c, switch).await?;
    if generation.graph != planned.graph {
        return Err(ComponentError::Conflict {
            expected: install.expected_revision,
            actual: generation.revision,
        });
    }
    Ok((generation, returned))
}

struct Known {
    refused: Refusals,
    heard: Vec<ComponentSubscription>,
}

impl Known {
    async fn load(c: &mut PgConnection, scope: &str, active: i64) -> Result<Self, ComponentError> {
        let refused = refusals(c, scope).await?;
        let graph = load_graph(c, scope, active).await?;
        let members = graph.map(|(_, graph)| graph.order).unwrap_or_default();
        let mut heard = subscriptions(c, scope, &members).await?;
        heard.retain(|one| one.approved && !refused.event(&one.consumer, &one.source, &one.name));
        Ok(Self { refused, heard })
    }
}

async fn refused_for(
    tx: &mut PgConnection,
    install: &ComponentInstall<'_>,
    entered: &Entered<'_>,
) -> Result<Refusals, ComponentError> {
    let refused = refusals(tx, install.scope).await?;
    if entered.is_manager() {
        return Ok(refused.without(install.staging.artifact.plugin_id));
    }
    Ok(refused)
}

fn interface_name(interface: &str) -> &str {
    interface.split('@').next().unwrap_or_default()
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
    entered: &Entered<'_>,
) -> Result<Returned, ComponentError> {
    require_known_reach(tx, staging, entered).await?;
    let artifact = staging.artifact;
    let staged_by: Option<String> = sqlx::query_scalar(
        "SELECT authority FROM plugin_component_artifacts WHERE plugin_id = $1 AND digest = $2",
    )
    .bind(artifact.plugin_id)
    .bind(artifact.digest)
    .fetch_optional(&mut *tx)
    .await?;
    let admitted = match staged_by {
        Some(authority) => (authority == artifact.authority).then(Returned::default),
        None if version_is_taken(tx, staging).await? => None,
        None => stage_on(tx, staging, entered).await?,
    };
    let returned = admitted.ok_or(ComponentError::AdmissionRefused)?;
    sqlx::query(
        "UPDATE plugins SET version = $2, manifest_json = $3, source_registry_id = $4,
             installed_by = $5
         WHERE id = $1 AND runtime = 'component'",
    )
    .bind(artifact.plugin_id)
    .bind(artifact.version)
    .bind(staging.manifest)
    .bind(staging.registry_id)
    .bind(entered.by.id())
    .execute(&mut *tx)
    .await?;
    Ok(returned)
}

async fn version_is_taken(
    tx: &mut PgConnection,
    staging: &ComponentStaging<'_>,
) -> Result<bool, ComponentError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM plugin_component_versions
         WHERE plugin_id = $1 AND version = $2 AND digest <> $3)",
    )
    .bind(staging.artifact.plugin_id)
    .bind(staging.artifact.version)
    .bind(staging.artifact.digest)
    .fetch_one(tx)
    .await?)
}

async fn store_parts(
    tx: &mut PgConnection,
    install: &ComponentInstall<'_>,
    (refused, known): (&Refusals, &Known),
    entered: &Entered<'_>,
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
        let own = install.artifact();
        replace_on(tx, install.scope, &own, (&kept, &known.heard), entered).await?;
    }
    if let Some(artwork) = install.artwork {
        replace_app_artwork(tx, artifact.plugin_id, artwork).await?;
    }
    Ok(())
}

async fn replace_grants(
    tx: &mut PgConnection,
    install: &ComponentInstall<'_>,
    (refused, known): (&Refusals, &Known),
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    let artifact = install.staging.artifact;
    let held = granted(tx, install.scope).await?;
    clear_grants(tx, install.scope, artifact.plugin_id, entered.by).await?;
    let allowed = install.capabilities.iter().filter(|wanted| {
        !refused.permission(artifact.plugin_id, wanted.capability, wanted.resource)
    });
    for wanted in allowed {
        let is_held = held.iter().any(|one| {
            one.plugin == artifact.plugin_id
                && one.capability == wanted.capability
                && one.resource == wanted.resource.unwrap_or_default()
        });
        let is_refused =
            known
                .refused
                .permission(artifact.plugin_id, wanted.capability, wanted.resource);
        if !is_held || is_refused {
            entered.require_approval(|| wanted.capability.to_owned())?;
        }
        let grant = ComponentGrant {
            plugin: artifact.plugin_id,
            capability: wanted.capability,
            resource: wanted.resource,
        };
        grant_on(tx, install.scope, (&grant, artifact.digest), entered.by).await?;
    }
    Ok(())
}

async fn replace_approvals(
    tx: &mut PgConnection,
    install: &ComponentInstall<'_>,
    (refused, known): (&Refusals, &Known),
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    let artifact = install.staging.artifact;
    let own = (artifact.plugin_id, artifact.digest);
    let held = approved(tx, install.scope).await?;
    clear_connections(tx, install.scope, own, entered.by).await?;
    let allowed = install
        .connections
        .iter()
        .filter(|edge| !refused.connection(&edge.consumer, &edge.interface, &edge.provider));
    for edge in allowed {
        let is_held = held.iter().any(|one| {
            (&one.consumer, &one.provider) == (&edge.consumer, &edge.provider)
                && interface_name(&one.interface) == interface_name(&edge.interface)
        });
        let is_refused = known
            .refused
            .connection(&edge.consumer, &edge.interface, &edge.provider);
        if !is_held || is_refused {
            entered.require(tx, [edge.consumer.as_str()]).await?;
            entered.require_approval(|| interface_name(&edge.interface).to_owned())?;
        }
        connect_on(tx, install.scope, edge, entered.by).await?;
    }
    Ok(())
}
