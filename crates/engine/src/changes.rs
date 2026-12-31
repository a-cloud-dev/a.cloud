use acloud_apps::settings::SettingChange;
use acloud_apps::{DEFAULT_COMPONENT_SCOPE, Generation, Install};
use acloud_base::rights::{noting_rights, settle};
use acloud_platform::{ApprovedServer, NewSecret, purge_app};
use acloud_rights::Error as CapabilityError;

use super::failure::Failure;
use super::generations::Switch;
use super::many::{SetChange, Tried};
use super::surroundings::{Lost, apart};
use super::{Engine, Flight};
use acloud_core::iam::Operator;

#[derive(Clone)]
pub struct Changes {
    flight: Flight,
    operator: Operator,
}

impl Engine {
    pub async fn changes(&self, operator: Operator) -> Result<Changes, Failure> {
        let flight = self.flight().await?;
        Ok(Changes { flight, operator })
    }
}

impl From<Lost> for Failure {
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
        let db = self.flight.core.cloud.db.clone();
        let change = Box::pin(change(self.clone()));
        let around = self.flight.core.around.clone();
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

    pub async fn switch(&self, switch: Switch) -> Result<Generation, Failure> {
        self.made(|changes| async move {
            let core = &changes.flight.core;
            core.switch(switch, &changes.operator).await
        })
        .await
    }

    pub async fn install(&self, install: Install, turn_on: bool) -> Result<Generation, Failure> {
        self.made(|changes| async move {
            let core = &changes.flight.core;
            core.install_app(install, &changes.operator, turn_on).await
        })
        .await
    }

    pub async fn try_set(&self, change: SetChange) -> Result<(SetChange, Tried), Failure> {
        self.made(|changes| async move {
            let core = &changes.flight.core;
            let tried = core.try_set(&change, &changes.operator).await?;
            Ok((change, tried))
        })
        .await
    }

    pub async fn apply_set(&self, change: SetChange) -> Result<(), Failure> {
        self.made(|changes| async move {
            let core = &changes.flight.core;
            core.apply_set(change, &changes.operator).await
        })
        .await
    }

    pub async fn configure(
        &self,
        plugin: &str,
        settings: &[SettingChange],
    ) -> Result<(), CapabilityError> {
        let (plugin, settings) = (plugin.to_owned(), settings.to_vec());
        self.made(|changes| async move {
            let host = &changes.flight.core.services.capabilities;
            let by = changes.operator.by(&changes.flight.core.cloud);
            host.settings
                .write(DEFAULT_COMPONENT_SCOPE, &plugin, &settings, &by)
                .await
        })
        .await
    }

    pub async fn keep_secret(
        &self,
        plugin: &str,
        name: &str,
        new: Option<NewSecret>,
    ) -> Result<(), CapabilityError> {
        let (plugin, name) = (plugin.to_owned(), name.to_owned());
        self.made(|changes| async move {
            let host = &changes.flight.core.services.capabilities;
            let at = (DEFAULT_COMPONENT_SCOPE, plugin.as_str(), name.as_str());
            let by = changes.operator.by(&changes.flight.core.cloud);
            host.secrets.administer(at, new.as_ref(), &by).await
        })
        .await
    }

    pub async fn delete_key(
        &self,
        plugin: &str,
        (tenant, name): (&str, &str),
    ) -> Result<(), CapabilityError> {
        let (plugin, tenant, name) = (plugin.to_owned(), tenant.to_owned(), name.to_owned());
        self.made(|changes| async move {
            let host = &changes.flight.core.services.capabilities;
            let key = (tenant.as_str(), plugin.as_str(), name.as_str());
            let by = changes.operator.by(&changes.flight.core.cloud);
            host.keys.delete(key, &by).await
        })
        .await
    }

    pub async fn delete_app_data(&self, plugin: &str) -> Result<(), CapabilityError> {
        let plugin = plugin.to_owned();
        self.made(|changes| async move {
            let core = &changes.flight.core;
            let by = changes.operator.by(&core.cloud);
            purge_app(&core.cloud, &core.services.sql, &plugin, &by).await
        })
        .await
    }

    pub async fn approve_server(
        &self,
        plugin: &str,
        server: &ApprovedServer,
    ) -> Result<(), CapabilityError> {
        let (plugin, server) = (plugin.to_owned(), server.clone());
        self.made(|changes| async move {
            let host = &changes.flight.core.services.capabilities;
            let at = (DEFAULT_COMPONENT_SCOPE, plugin.as_str());
            let by = changes.operator.by(&changes.flight.core.cloud);
            host.servers.approve(at, &server, &by).await
        })
        .await
    }

    pub async fn allow_in_network(
        &self,
        plugin: &str,
        (host, port): (&str, i32),
    ) -> Result<(), CapabilityError> {
        let (plugin, host) = (plugin.to_owned(), host.to_owned());
        self.made(|changes| async move {
            let servers = &changes.flight.core.services.capabilities.servers;
            let at = (DEFAULT_COMPONENT_SCOPE, plugin.as_str());
            let by = changes.operator.by(&changes.flight.core.cloud);
            servers.allow_in_network(at, (&host, port), &by).await
        })
        .await
    }

    pub async fn remove_server(
        &self,
        plugin: &str,
        (host, port): (&str, i32),
    ) -> Result<(), CapabilityError> {
        let (plugin, host) = (plugin.to_owned(), host.to_owned());
        self.made(|changes| async move {
            let servers = &changes.flight.core.services.capabilities.servers;
            let at = (DEFAULT_COMPONENT_SCOPE, plugin.as_str());
            let by = changes.operator.by(&changes.flight.core.cloud);
            servers.remove(at, (&host, port), &by).await
        })
        .await
    }
}
