use std::collections::BTreeSet;

use sqlx::PgConnection;

use super::super::Plugins;
use super::interface::Interface;
use super::ports::{is_port_capability, port_capability};

const LOAD: &str =
    "SELECT plugin_id, kind, subject, object FROM plugin_component_refusals WHERE scope = $1";

const REMEMBER: &str = "INSERT INTO plugin_component_refusals
    (scope, plugin_id, kind, subject, object)
    SELECT $1, id, $3, $4, $5 FROM plugins WHERE id = $2
    ON CONFLICT DO NOTHING";

const FORGET: &str = "DELETE FROM plugin_component_refusals
    WHERE (scope, plugin_id, kind, subject, object) = ($1, $2, $3, $4, $5)";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, sqlx::FromRow)]
pub struct ComponentRefusal {
    pub plugin_id: String,
    pub kind: String,
    pub subject: String,
    pub object: String,
}

impl ComponentRefusal {
    fn new(plugin: &str, kind: &str, subject: &str, object: &str) -> Self {
        Self {
            plugin_id: plugin.to_owned(),
            kind: kind.to_owned(),
            subject: subject.to_owned(),
            object: object.to_owned(),
        }
    }

    pub(super) fn permission(plugin: &str, capability: &str, resource: Option<&str>) -> Self {
        let subject = if is_port_capability(capability) {
            port_capability(true)
        } else {
            capability
        };
        Self::new(plugin, "permission", subject, resource.unwrap_or_default())
    }

    pub(super) fn connection(consumer: &str, interface: &str, provider: &str) -> Self {
        let name = Interface::parse(interface).map(|found| found.name);
        Self::new(
            consumer,
            "connection",
            name.as_deref().unwrap_or(interface),
            provider,
        )
    }

    pub(super) fn event(consumer: &str, source: &str, name: &str) -> Self {
        Self::new(consumer, "event", name, source)
    }
}

#[derive(Debug, Default)]
pub struct ComponentRefusals(BTreeSet<ComponentRefusal>);

impl ComponentRefusals {
    pub fn of<'a>(&'a self, plugin: &'a str) -> impl Iterator<Item = &'a ComponentRefusal> {
        self.0.iter().filter(move |found| found.plugin_id == plugin)
    }

    pub fn permission(&self, plugin: &str, capability: &str, resource: Option<&str>) -> bool {
        self.0
            .contains(&ComponentRefusal::permission(plugin, capability, resource))
    }

    pub fn connection(&self, consumer: &str, interface: &str, provider: &str) -> bool {
        self.0
            .contains(&ComponentRefusal::connection(consumer, interface, provider))
    }

    pub fn event(&self, consumer: &str, source: &str, name: &str) -> bool {
        self.0
            .contains(&ComponentRefusal::event(consumer, source, name))
    }
}

pub(super) async fn load(tx: &mut PgConnection, scope: &str) -> crate::Result<ComponentRefusals> {
    let found: Vec<ComponentRefusal> = sqlx::query_as(LOAD).bind(scope).fetch_all(tx).await?;
    Ok(ComponentRefusals(found.into_iter().collect()))
}

pub(super) async fn decide(
    tx: &mut PgConnection,
    scope: &str,
    refusal: &ComponentRefusal,
    is_allowed: bool,
) -> crate::Result<()> {
    sqlx::query(if is_allowed { FORGET } else { REMEMBER })
        .bind(scope)
        .bind(&refusal.plugin_id)
        .bind(&refusal.kind)
        .bind(&refusal.subject)
        .bind(&refusal.object)
        .execute(tx)
        .await?;
    Ok(())
}

impl Plugins {
    pub async fn component_refusals(&self, scope: &str) -> crate::Result<ComponentRefusals> {
        let mut connection = self.db.acquire().await?;
        load(&mut connection, scope).await
    }
}
