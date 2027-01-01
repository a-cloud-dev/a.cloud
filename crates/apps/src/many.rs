use std::collections::BTreeSet;

use acloud_base::Tx;
use acloud_people::By;
use sqlx::PgConnection;

use super::artifacts::{Returned, set_desired_on};
use super::door::{Entered, enter_everything};
use super::error::ComponentError;
use super::generations::{Generation, load_graph};
use super::install::{ComponentInstall, admit};
use super::placing::{Known, place, refused_for};
use super::resolve::{ArtifactRef, Graph};
use super::switch::{Cutover, Expected, Switch, apply, lock_expected};
use super::turn::take_away;
use super::withdrawals::refuse_start;

#[derive(Clone, Copy)]
pub struct ComponentSet<'a> {
    pub scope: &'a str,
    pub expected_revision: i64,
    pub named: &'a [String],
    pub installs: &'a [ComponentInstall<'a>],
    pub on: &'a [String],
    pub off: &'a [String],
    pub removed: &'a [String],
}

#[derive(Debug, Default)]
pub struct Switched {
    pub generation: Option<Generation>,
    pub returned: Vec<Returned>,
}

impl ComponentSet<'_> {
    fn installed(&self) -> impl Iterator<Item = &str> {
        let apps = self.installs.iter();
        apps.map(|install| install.staging.artifact.plugin_id)
    }

    fn apps(&self) -> BTreeSet<&str> {
        let named = self.named.iter().chain(self.on);
        let named = named.chain(self.off).chain(self.removed);
        self.installed().chain(named.map(String::as_str)).collect()
    }

    fn members(&self, before: Option<&Graph>) -> Vec<ArtifactRef> {
        let replaced: BTreeSet<&str> = self.installed().collect();
        let staying = before.into_iter().flat_map(|graph| &graph.order);
        staying
            .filter(|member| !replaced.contains(member.plugin.as_str()))
            .filter(|member| !self.removed.contains(&member.plugin))
            .cloned()
            .chain(self.installs.iter().map(ComponentInstall::artifact))
            .collect()
    }

    fn require_unneeded(&self, before: Option<&Graph>) -> Result<(), ComponentError> {
        let renewed: BTreeSet<&str> = self.installed().collect();
        let mut edges = before.into_iter().flat_map(|graph| &graph.edges);
        let needed = edges.find(|edge| {
            edge.required
                && self.removed.contains(&edge.provider)
                && !self.removed.contains(&edge.consumer)
                && !renewed.contains(edge.consumer.as_str())
        });
        needed.map_or(Ok(()), |edge| {
            let reason = format!("{} still needs {}", edge.consumer, edge.provider);
            Err(acloud_base::Error::invalid("plugin", reason).into())
        })
    }

    const fn is_switching(&self) -> bool {
        !(self.installs.is_empty() && self.on.is_empty() && self.removed.is_empty())
    }
}

pub async fn switch_set(
    tx: &mut Tx,
    set: &ComponentSet<'_>,
    by: &By<'_>,
) -> Result<Switched, ComponentError> {
    set.installs.iter().try_for_each(ComponentInstall::check)?;
    let c = tx.conn().await?;
    let entered = enter_everything(c, by).await?;
    entered.require(c, set.apps()).await?;
    let expected = Expected::Revision(set.expected_revision);
    let state = lock_expected(c, set.scope, expected).await?;
    let before = load_graph(c, set.scope, state.active_generation).await?;
    let before = before.map(|(_, graph)| graph);
    set.require_unneeded(before.as_ref())?;
    let known = Known::load(c, set.scope, state.active_generation).await?;
    let returned = admitted(c, set, &entered).await?;
    let refused = refused_for(c, set.installs, &entered).await?;
    place(c, set.installs, (&refused, &known), &entered).await?;
    let generation = if set.is_switching() {
        let switch = Switch {
            scope: set.scope,
            state,
            artifacts: &set.members(before.as_ref()),
            restored: None,
            cutover: Cutover::Drain,
            entered: &entered,
        };
        Some(apply(c, switch).await?)
    } else {
        None
    };
    ended(c, set, &entered).await?;
    Ok(Switched {
        generation,
        returned,
    })
}

async fn ended(
    c: &mut PgConnection,
    set: &ComponentSet<'_>,
    entered: &Entered<'_>,
) -> Result<(), ComponentError> {
    for app in set.removed {
        take_away(c, app, entered).await?;
    }
    for app in set.off {
        set_desired_on(c, app, false, entered.by).await?;
    }
    Ok(())
}

async fn admitted(
    c: &mut PgConnection,
    set: &ComponentSet<'_>,
    entered: &Entered<'_>,
) -> Result<Vec<Returned>, ComponentError> {
    let mut returned = Vec::new();
    for install in set.installs {
        returned.push(admit(c, &install.staging, entered).await?);
        set_desired_on(c, install.staging.artifact.plugin_id, true, entered.by).await?;
    }
    let renewed: BTreeSet<&str> = set.installed().collect();
    for app in set.on {
        if !renewed.contains(app.as_str()) {
            refuse_start(c, app).await?;
        }
        set_desired_on(c, app, true, entered.by).await?;
    }
    for app in set.removed {
        set_desired_on(c, app, false, entered.by).await?;
    }
    Ok(returned)
}
