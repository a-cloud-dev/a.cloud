use std::collections::BTreeSet;

use sqlx::PgConnection;

use acloud_base::Result;
use acloud_people::Administrator;
use serde_json::json;

use crate::audit::record_by;
use crate::grants::lock_scope;
use crate::ports::{is_port_capability, port_capability};

const LOAD: &str =
    "SELECT plugin_id, kind, subject, object FROM plugin_component_refusals WHERE scope = $1";

const REMEMBER: &str = "INSERT INTO plugin_component_refusals
    (scope, plugin_id, kind, subject, object)
    SELECT $1, id, $3, $4, $5 FROM plugins WHERE id = $2
    ON CONFLICT DO NOTHING";

const FORGET: &str = "DELETE FROM plugin_component_refusals
    WHERE (scope, plugin_id, kind, subject, object) = ($1, $2, $3, $4, $5)";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, sqlx::FromRow)]
pub struct Refusal {
    pub plugin_id: String,
    pub kind: String,
    pub subject: String,
    pub object: String,
}

impl Refusal {
    fn new(plugin: &str, kind: &str, subject: &str, object: &str) -> Self {
        Self {
            plugin_id: plugin.to_owned(),
            kind: kind.to_owned(),
            subject: subject.to_owned(),
            object: object.to_owned(),
        }
    }

    pub fn permission(plugin: &str, capability: &str, resource: Option<&str>) -> Self {
        let subject = if is_port_capability(capability) {
            port_capability(true)
        } else {
            capability
        };
        Self::new(plugin, "permission", subject, resource.unwrap_or_default())
    }

    pub fn connection(consumer: &str, interface: &str, provider: &str) -> Self {
        let name = interface
            .split_once('@')
            .map_or(interface, |(name, _)| name);
        Self::new(consumer, "connection", name, provider)
    }

    pub fn event(consumer: &str, source: &str, name: &str) -> Self {
        Self::new(consumer, "event", name, source)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Refusals(BTreeSet<Refusal>);

impl Refusals {
    pub fn of<'a>(&'a self, plugin: &'a str) -> impl Iterator<Item = &'a Refusal> {
        self.0.iter().filter(move |found| found.plugin_id == plugin)
    }

    #[must_use]
    pub fn without(self, plugin: &str) -> Self {
        let others = self.0.into_iter().filter(|found| found.plugin_id != plugin);
        Self(others.collect())
    }

    pub fn permission(&self, plugin: &str, capability: &str, resource: Option<&str>) -> bool {
        self.0
            .contains(&Refusal::permission(plugin, capability, resource))
    }

    pub fn connection(&self, consumer: &str, interface: &str, provider: &str) -> bool {
        self.0
            .contains(&Refusal::connection(consumer, interface, provider))
    }

    pub fn event(&self, consumer: &str, source: &str, name: &str) -> bool {
        self.0.contains(&Refusal::event(consumer, source, name))
    }
}

pub async fn refusals(tx: &mut PgConnection, scope: &str) -> Result<Refusals> {
    let found: Vec<Refusal> = sqlx::query_as(LOAD).bind(scope).fetch_all(tx).await?;
    Ok(Refusals(found.into_iter().collect()))
}

pub(crate) async fn remember(
    tx: &mut PgConnection,
    scope: &str,
    refusal: &Refusal,
    is_allowed: bool,
) -> Result<bool> {
    let changed = sqlx::query(if is_allowed { FORGET } else { REMEMBER })
        .bind(scope)
        .bind(&refusal.plugin_id)
        .bind(&refusal.kind)
        .bind(&refusal.subject)
        .bind(&refusal.object)
        .execute(tx)
        .await?;
    Ok(changed.rows_affected() != 0)
}

#[derive(Clone, Copy, Debug)]
pub struct EventChoice<'a> {
    pub consumer: &'a str,
    pub consumer_digest: &'a str,
    pub source: &'a str,
    pub name: &'a str,
    pub is_allowed: bool,
}

pub async fn decide_event(
    tx: &mut PgConnection,
    scope: &str,
    choice: &EventChoice<'_>,
    has_subscription_changed: bool,
    administrator: Administrator<'_>,
) -> Result<()> {
    lock_scope(tx, scope).await?;
    let refusal = Refusal::event(choice.consumer, choice.source, choice.name);
    let has_refusal_changed = remember(tx, scope, &refusal, choice.is_allowed).await?;
    if !has_subscription_changed && !has_refusal_changed {
        return Ok(());
    }
    let action = if choice.is_allowed {
        "component.approve_subscription"
    } else {
        "component.revoke_subscription"
    };
    let details = json!({
        "scope": scope, "source": choice.source, "name": choice.name,
        "consumer_digest": choice.consumer_digest,
    });
    record_by(tx, administrator, action, choice.consumer, details).await
}
