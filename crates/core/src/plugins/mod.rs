mod components;
mod data;
mod model;
mod store;

use sqlx::PgPool;

use crate::events::EventBus;

pub use components::{ActiveComponentBinding, ComponentArtifact, ComponentBinding};
pub use model::{
    InstalledPlugin, NewEntityLink, NewInstalledPlugin, PluginCollectionRow, PluginConfigEntry,
    PluginEntityLink, PluginGrant, PluginMount, PluginOutboxEvent, PluginRegistry,
};

#[derive(Clone)]
pub struct Plugins {
    pub(crate) db: PgPool,
    pub(crate) events: EventBus,
}

impl Plugins {
    pub(crate) fn new(db: PgPool, events: EventBus) -> Self {
        Self { db, events }
    }
}
