use acloud_apps::settings::SettingChange;
use acloud_apps::{DEFAULT_COMPONENT_SCOPE, Install};
use acloud_base::rights::{noting_rights, settle};
use acloud_platform::{ApprovedServer, NewSecret, purge_app};
use acloud_rights::Error as CapabilityError;
use laravel::task;

use super::failure::RuntimeFailure;
use super::generations::Switch;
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

impl Changes {
    async fn known_everywhere<T>(&self, change: impl Future<Output = T>) -> T {
        let (outcome, raised) = noting_rights(change).await;
        if let Some(raise) = raised {
            settle(&self.flight.engine.cloud.db, raise).await;
        }
        outcome
    }

    pub(crate) async fn switch(
        &self,
        switch: Switch,
    ) -> Result<acloud_apps::Generation, RuntimeFailure> {
        let changes = self.clone();
        task::spawn(async move {
            changes
                .known_everywhere(changes.flight.engine.switch(switch, &changes.operator))
                .await
        })
        .await
        .map_err(|_| RuntimeFailure::Stopped)?
    }

    pub(crate) async fn install(
        &self,
        install: Install,
        turn_on: bool,
    ) -> Result<acloud_apps::Generation, RuntimeFailure> {
        let changes = self.clone();
        task::spawn(async move {
            changes
                .known_everywhere(changes.flight.engine.install_app(
                    install,
                    &changes.operator,
                    turn_on,
                ))
                .await
        })
        .await
        .map_err(|_| RuntimeFailure::Stopped)?
    }

    pub(crate) async fn configure(
        &self,
        plugin: &str,
        changes: &[SettingChange],
    ) -> Result<(), CapabilityError> {
        self.flight
            .engine
            .services
            .capabilities
            .settings
            .write(DEFAULT_COMPONENT_SCOPE, plugin, changes, self.operator.id())
            .await
    }

    pub(crate) async fn keep_secret(
        &self,
        plugin: &str,
        name: &str,
        new: Option<&NewSecret>,
    ) -> Result<(), CapabilityError> {
        self.flight
            .engine
            .services
            .capabilities
            .secrets
            .administer(
                (DEFAULT_COMPONENT_SCOPE, plugin, name),
                new,
                self.operator.id(),
            )
            .await
    }

    pub(crate) async fn delete_key(
        &self,
        plugin: &str,
        (tenant, name): (&str, &str),
    ) -> Result<(), CapabilityError> {
        self.flight
            .engine
            .services
            .capabilities
            .keys
            .delete((tenant, plugin, name), self.operator.id())
            .await
    }

    pub(crate) async fn delete_app_data(&self, plugin: &str) -> Result<(), CapabilityError> {
        let cloud = &self.flight.engine.cloud;
        purge_app(
            cloud,
            &self.flight.engine.services.sql,
            plugin,
            &self.operator.by(cloud),
        )
        .await
    }

    pub(crate) async fn approve_server(
        &self,
        plugin: &str,
        server: &ApprovedServer,
    ) -> Result<(), CapabilityError> {
        self.flight
            .engine
            .services
            .capabilities
            .servers
            .approve(
                (DEFAULT_COMPONENT_SCOPE, plugin),
                server,
                self.operator.id(),
            )
            .await
    }

    pub(crate) async fn allow_in_network(
        &self,
        plugin: &str,
        server: (&str, i32),
    ) -> Result<(), CapabilityError> {
        self.flight
            .engine
            .services
            .capabilities
            .servers
            .allow_in_network(
                (DEFAULT_COMPONENT_SCOPE, plugin),
                server,
                self.operator.id(),
            )
            .await
    }

    pub(crate) async fn remove_server(
        &self,
        plugin: &str,
        server: (&str, i32),
    ) -> Result<(), CapabilityError> {
        self.flight
            .engine
            .services
            .capabilities
            .servers
            .remove(
                (DEFAULT_COMPONENT_SCOPE, plugin),
                server,
                self.operator.id(),
            )
            .await
    }
}
