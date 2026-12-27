use std::collections::HashMap;
use std::sync::Arc;

use acloud_runtime::Absence;
use tokio::sync::OwnedRwLockReadGuard;
use tokio_util::sync::CancellationToken;

use super::engine::Engine;
use super::failure::RuntimeFailure;
use super::generations::Lease;
use super::surroundings::apart;
use super::wire::{HttpReply, HttpRequest};
use super::{ComponentRuntime, State};

#[derive(Clone)]
pub(crate) struct Flight {
    pub(super) engine: Arc<Engine>,
    _guard: Arc<OwnedRwLockReadGuard<()>>,
}

pub(super) const fn told(why: Absence) -> &'static str {
    match why {
        Absence::Preparing => "is still being prepared",
        Absence::NeedsUpdate => "needs an update",
        Absence::Refused => "could not be started here",
    }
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
        let around = self.engine.around.clone();
        apart(&*around, async move { flight.engine.synchronize().await })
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

    pub(crate) async fn absences(&self) -> HashMap<String, Absence> {
        let Ok(lease) = self.lease().await else {
            return HashMap::new();
        };
        let left_out = lease.serving.left_out.iter();
        left_out
            .map(|(app, why)| (app.clone(), why.into()))
            .collect()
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
