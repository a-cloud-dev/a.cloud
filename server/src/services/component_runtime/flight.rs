use std::collections::HashSet;
use std::sync::Arc;

use crate::support::by::Operator;
use acloud_apps::{ArtifactRef, DEFAULT_COMPONENT_SCOPE};
use acloud_core::capabilities::CapabilityError;
use acloud_platform::{ApprovedServer, Host, NewSecret, SettingChange, purge_app};
use laravel::task;
use tokio::sync::OwnedRwLockReadGuard;
use tokio_util::sync::CancellationToken;

use super::engine::Engine;
use super::failure::RuntimeFailure;
use super::generations::{Lease, Status, Switch};
use super::install::AppInstall;
use super::platform::PendingMigration;
use super::wire::{HttpReply, HttpRequest};
use super::{ComponentRuntime, State};

#[derive(Clone)]
pub(crate) struct Flight {
    pub(super) engine: Arc<Engine>,
    _guard: Arc<OwnedRwLockReadGuard<()>>,
}

pub(crate) enum Absence {
    Preparing,
    NeedsUpdate,
}

impl ComponentRuntime {
    pub(crate) async fn flight(&self) -> Result<Flight, RuntimeFailure> {
        let guard = self.1.clone().read_owned().await;
        match &*self.0.lock().await {
            State::Running(engine) => Ok(Flight {
                engine: engine.clone(),
                _guard: Arc::new(guard),
            }),
            _ => Err(RuntimeFailure::Stopped),
        }
    }
}

impl Flight {
    pub(super) fn engine(&self) -> &Engine {
        &self.engine
    }

    pub(crate) async fn lease(&self) -> Result<Lease, RuntimeFailure> {
        let active = self.engine.active_number().await?;
        if let Some(lease) = self.engine.leased(active) {
            return Ok(lease);
        }
        let flight = self.clone();
        task::spawn(async move { flight.engine.synchronize().await })
            .await
            .map_err(|_| RuntimeFailure::Stopped)?
    }

    pub(crate) async fn works_without(&self, plugin: &str) -> Vec<String> {
        let Ok(lease) = self.lease().await else {
            return Vec::new();
        };
        let found = lease.serving.works_without.get(plugin);
        found.cloned().unwrap_or_default()
    }

    pub(crate) async fn absence(&self, plugin: &str) -> Option<Absence> {
        let serving = self.lease().await.ok()?.serving;
        if serving.preparing.contains_key(plugin) {
            return Some(Absence::Preparing);
        }
        let is_outdated = serving.left_out.contains(plugin);
        is_outdated.then_some(Absence::NeedsUpdate)
    }

    pub(crate) async fn left_out(&self) -> HashSet<String> {
        let lease = self.lease().await;
        lease
            .map(|lease| {
                let serving = &lease.serving;
                let is_outdated = |app: &&String| !serving.preparing.contains_key(*app);
                serving
                    .left_out
                    .iter()
                    .filter(is_outdated)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(crate) async fn preparing(&self) -> HashSet<String> {
        let lease = self.lease().await;
        lease
            .map(|lease| lease.serving.preparing.keys().cloned().collect())
            .unwrap_or_default()
    }

    pub(crate) async fn switch(
        &self,
        switch: Switch,
    ) -> Result<acloud_apps::Generation, RuntimeFailure> {
        let flight = self.clone();
        task::spawn(async move { flight.engine.switch(switch).await })
            .await
            .map_err(|_| RuntimeFailure::Stopped)?
    }

    pub(crate) async fn install(
        &self,
        install: AppInstall,
    ) -> Result<acloud_apps::Generation, RuntimeFailure> {
        let flight = self.clone();
        task::spawn(async move { flight.engine.install_app(install).await })
            .await
            .map_err(|_| RuntimeFailure::Stopped)?
    }

    pub(crate) async fn pending(
        &self,
        order: &[ArtifactRef],
    ) -> Result<Vec<PendingMigration>, RuntimeFailure> {
        Ok(self.engine.services.pending(order).await?)
    }

    pub(crate) async fn configure(
        &self,
        plugin: &str,
        changes: &[SettingChange],
        operator: i64,
    ) -> Result<(), CapabilityError> {
        self.engine
            .services
            .capabilities
            .settings
            .write(DEFAULT_COMPONENT_SCOPE, plugin, changes, operator)
            .await
    }

    pub(crate) async fn keep_secret(
        &self,
        plugin: &str,
        name: &str,
        new: Option<&NewSecret>,
        operator: i64,
    ) -> Result<(), CapabilityError> {
        self.engine
            .services
            .capabilities
            .secrets
            .administer((DEFAULT_COMPONENT_SCOPE, plugin, name), new, operator)
            .await
    }

    pub(crate) async fn delete_key(
        &self,
        plugin: &str,
        (tenant, name): (&str, &str),
        operator: i64,
    ) -> Result<(), CapabilityError> {
        self.engine
            .services
            .capabilities
            .keys
            .delete((tenant, plugin, name), operator)
            .await
    }

    pub(crate) async fn delete_app_data(
        &self,
        plugin: &str,
        operator: &Operator,
    ) -> Result<(), CapabilityError> {
        let cloud = &self.engine.cloud;
        purge_app(
            cloud,
            &self.engine.services.sql,
            plugin,
            &operator.by(cloud),
        )
        .await
    }

    pub(crate) async fn approve_server(
        &self,
        plugin: &str,
        server: &ApprovedServer,
        operator: i64,
    ) -> Result<(), CapabilityError> {
        self.engine
            .services
            .capabilities
            .servers
            .approve((DEFAULT_COMPONENT_SCOPE, plugin), server, operator)
            .await
    }

    pub(crate) async fn allow_in_network(
        &self,
        plugin: &str,
        server: (&str, i32),
        operator: i64,
    ) -> Result<(), CapabilityError> {
        self.engine
            .services
            .capabilities
            .servers
            .allow_in_network((DEFAULT_COMPONENT_SCOPE, plugin), server, operator)
            .await
    }

    pub(crate) async fn remove_server(
        &self,
        plugin: &str,
        server: (&str, i32),
        operator: i64,
    ) -> Result<(), CapabilityError> {
        self.engine
            .services
            .capabilities
            .servers
            .remove((DEFAULT_COMPONENT_SCOPE, plugin), server, operator)
            .await
    }

    pub(crate) fn capabilities(&self) -> &Host {
        &self.engine.services.capabilities
    }

    pub(crate) async fn status(&self) -> Result<Status, RuntimeFailure> {
        self.engine.status().await
    }

    pub(crate) async fn handle_http(
        &self,
        plugin: &str,
        caller: acloud_runtime::Caller,
        request: HttpRequest,
    ) -> Result<HttpReply, RuntimeFailure> {
        let lease = self.lease().await?;
        let cancel = CancellationToken::new();
        self.engine
            .handle_http(&lease, plugin, caller, request, cancel)
            .await
    }
}
