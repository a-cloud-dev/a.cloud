use acloud_rights::{Refusals, clear_connections, clear_grants, refusals};
use sqlx::PgConnection;

use super::DEFAULT_COMPONENT_SCOPE;
use super::artwork::replace_app_artwork;
use super::door::Entered;
use super::error::ComponentError;
use super::generations::load_graph;
use super::install::ComponentInstall;
use super::inventory::{approved, granted};
use super::pages::store_page;
use super::permit::{ComponentGrant, connect_on, grant_on};
use super::resolve::ComponentEdge;
use super::subscriptions::{ComponentSubscription, replace_on, subscriptions};

pub(super) struct Known {
    refused: Refusals,
    heard: Vec<ComponentSubscription>,
}

impl Known {
    pub(super) async fn load(
        c: &mut PgConnection,
        scope: &str,
        active: i64,
    ) -> Result<Self, ComponentError> {
        let refused = refusals(c, scope).await?;
        let graph = load_graph(c, scope, active).await?;
        let members = graph.map(|(_, graph)| graph.order).unwrap_or_default();
        let mut heard = subscriptions(c, scope, &members).await?;
        heard.retain(|one| one.approved && !refused.event(&one.consumer, &one.source, &one.name));
        Ok(Self { refused, heard })
    }
}

pub(super) async fn refused_for(
    tx: &mut PgConnection,
    installs: &[ComponentInstall<'_>],
    entered: &Entered<'_>,
) -> Result<Refusals, ComponentError> {
    let Some(first) = installs.first().filter(|_| entered.is_manager()) else {
        let scope = installs
            .first()
            .map_or(DEFAULT_COMPONENT_SCOPE, |one| one.scope);
        return Ok(refusals(tx, scope).await?);
    };
    let refused = refusals(tx, first.scope).await?;
    let apps = installs.iter().map(|one| one.staging.artifact.plugin_id);
    Ok(apps.fold(refused, |refused, app| refused.without(app)))
}

pub(super) async fn place(
    c: &mut PgConnection,
    installs: &[ComponentInstall<'_>],
    seen: (&Refusals, &Known),
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    for install in installs {
        replace_grants(c, install, seen, entered).await?;
    }
    replace_approvals(c, installs, seen, entered).await?;
    for install in installs {
        store_parts(c, install, seen, entered).await?;
    }
    Ok(())
}

fn interface_name(interface: &str) -> &str {
    interface.split('@').next().unwrap_or_default()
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
    installs: &[ComponentInstall<'_>],
    seen: (&Refusals, &Known),
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    let Some(first) = installs.first() else {
        return Ok(());
    };
    let held = approved(tx, first.scope).await?;
    for install in installs {
        let artifact = install.staging.artifact;
        let own = (artifact.plugin_id, artifact.digest);
        clear_connections(tx, install.scope, own, entered.by).await?;
    }
    for install in installs {
        for edge in install.connections {
            connected(tx, (install.scope, edge), (&held, seen), entered).await?;
        }
    }
    Ok(())
}

async fn connected(
    tx: &mut PgConnection,
    (scope, edge): (&str, &ComponentEdge),
    (held, (refused, known)): (&[ComponentEdge], (&Refusals, &Known)),
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    if refused.connection(&edge.consumer, &edge.interface, &edge.provider) {
        return Ok(());
    }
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
    connect_on(tx, scope, edge, entered.by).await?;
    Ok(())
}
