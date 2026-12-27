use acloud_apps::settings::SettingChange;
use acloud_apps::{DEFAULT_COMPONENT_SCOPE, Generation, Install};
use acloud_base::rights::{noting_rights, settle};
use acloud_platform::{ApprovedServer, NewSecret, purge_app};
use acloud_rights::Error as CapabilityError;

use super::failure::RuntimeFailure;
use super::generations::Switch;
use super::surroundings::{Lost, apart};
use super::{ComponentRuntime, Flight};
use crate::support::by::Operator;

#[derive(Clone)]
pub(crate) struct Changes {
    flight: Flight,
    operator: Operator,
}

impl ComponentRuntime {
    pub(crate) async fn changes(&self, operator: Operator) -> Result<Changes, RuntimeFailure> {
        let flight = self.flight().await?;
        Ok(Changes { flight, operator })
    }
}

impl From<Lost> for RuntimeFailure {
    fn from(_: Lost) -> Self {
        Self::Stopped
    }
}

impl From<Lost> for CapabilityError {
    fn from(_: Lost) -> Self {
        Self::Unavailable
    }
}

impl Changes {
    async fn made<T, E, F>(&self, change: impl FnOnce(Self) -> F) -> Result<T, E>
    where
        T: Send + 'static,
        E: From<Lost> + Send + 'static,
        F: Future<Output = Result<T, E>> + Send + 'static,
    {
        let db = self.flight.engine.cloud.db.clone();
        let change = Box::pin(change(self.clone()));
        let around = self.flight.engine.around.clone();
        apart(&*around, async move {
            let (outcome, raised) = noting_rights(change).await;
            if let Some(raise) = raised {
                settle(&db, raise).await;
            }
            outcome
        })
        .await
        .unwrap_or_else(|_| Err(Lost.into()))
    }

    pub(crate) async fn switch(&self, switch: Switch) -> Result<Generation, RuntimeFailure> {
        self.made(|changes| async move {
            let engine = &changes.flight.engine;
            engine.switch(switch, &changes.operator).await
        })
        .await
    }

    pub(crate) async fn install(
        &self,
        install: Install,
        turn_on: bool,
    ) -> Result<Generation, RuntimeFailure> {
        self.made(|changes| async move {
            let engine = &changes.flight.engine;
            engine
                .install_app(install, &changes.operator, turn_on)
                .await
        })
        .await
    }

    pub(crate) async fn configure(
        &self,
        plugin: &str,
        settings: &[SettingChange],
    ) -> Result<(), CapabilityError> {
        let (plugin, settings) = (plugin.to_owned(), settings.to_vec());
        self.made(|changes| async move {
            let host = &changes.flight.engine.services.capabilities;
            let actor = changes.operator.id();
            host.settings
                .write(DEFAULT_COMPONENT_SCOPE, &plugin, &settings, actor)
                .await
        })
        .await
    }

    pub(crate) async fn keep_secret(
        &self,
        plugin: &str,
        name: &str,
        new: Option<NewSecret>,
    ) -> Result<(), CapabilityError> {
        let (plugin, name) = (plugin.to_owned(), name.to_owned());
        self.made(|changes| async move {
            let host = &changes.flight.engine.services.capabilities;
            let at = (DEFAULT_COMPONENT_SCOPE, plugin.as_str(), name.as_str());
            host.secrets
                .administer(at, new.as_ref(), changes.operator.id())
                .await
        })
        .await
    }

    pub(crate) async fn delete_key(
        &self,
        plugin: &str,
        (tenant, name): (&str, &str),
    ) -> Result<(), CapabilityError> {
        let (plugin, tenant, name) = (plugin.to_owned(), tenant.to_owned(), name.to_owned());
        self.made(|changes| async move {
            let host = &changes.flight.engine.services.capabilities;
            let key = (tenant.as_str(), plugin.as_str(), name.as_str());
            host.keys.delete(key, changes.operator.id()).await
        })
        .await
    }

    pub(crate) async fn delete_app_data(&self, plugin: &str) -> Result<(), CapabilityError> {
        let plugin = plugin.to_owned();
        self.made(|changes| async move {
            let engine = &changes.flight.engine;
            let by = changes.operator.by(&engine.cloud);
            purge_app(&engine.cloud, &engine.services.sql, &plugin, &by).await
        })
        .await
    }

    pub(crate) async fn approve_server(
        &self,
        plugin: &str,
        server: &ApprovedServer,
    ) -> Result<(), CapabilityError> {
        let (plugin, server) = (plugin.to_owned(), server.clone());
        self.made(|changes| async move {
            let host = &changes.flight.engine.services.capabilities;
            let at = (DEFAULT_COMPONENT_SCOPE, plugin.as_str());
            host.servers
                .approve(at, &server, changes.operator.id())
                .await
        })
        .await
    }

    pub(crate) async fn allow_in_network(
        &self,
        plugin: &str,
        (host, port): (&str, i32),
    ) -> Result<(), CapabilityError> {
        let (plugin, host) = (plugin.to_owned(), host.to_owned());
        self.made(|changes| async move {
            let servers = &changes.flight.engine.services.capabilities.servers;
            let at = (DEFAULT_COMPONENT_SCOPE, plugin.as_str());
            let actor = changes.operator.id();
            servers.allow_in_network(at, (&host, port), actor).await
        })
        .await
    }

    pub(crate) async fn remove_server(
        &self,
        plugin: &str,
        (host, port): (&str, i32),
    ) -> Result<(), CapabilityError> {
        let (plugin, host) = (plugin.to_owned(), host.to_owned());
        self.made(|changes| async move {
            let servers = &changes.flight.engine.services.capabilities.servers;
            let at = (DEFAULT_COMPONENT_SCOPE, plugin.as_str());
            let actor = changes.operator.id();
            servers.remove(at, (&host, port), actor).await
        })
        .await
    }
}
