use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use acloud_runtime::Absence;
use tokio::sync::OwnedRwLockReadGuard;
use tokio_util::sync::CancellationToken;

use super::failure::Failure;
use super::generations::Lease;
use super::running::Core;
use super::surroundings::apart;
use super::wire::{HttpReply, HttpRequest};
use super::{Engine, State};

const KEEPS_ITS_GENERATION: Duration = Duration::from_secs(1);

#[derive(Clone, Copy)]
struct Known {
    number: i64,
    asked_at: Instant,
}

#[derive(Clone)]
pub struct Flight {
    pub(super) core: Arc<Core>,
    known: Arc<Mutex<Option<Known>>>,
    _guard: Arc<OwnedRwLockReadGuard<()>>,
}

pub(super) const fn told(why: Absence) -> &'static str {
    match why {
        Absence::Preparing => "is still being prepared",
        Absence::NeedsUpdate => "needs an update",
        Absence::Refused => "could not be started here",
    }
}

impl Engine {
    pub async fn flight(&self) -> Result<Flight, Failure> {
        let guard = self.drain.clone().read_owned().await;
        match &*self.state.lock().await {
            State::Running(core) => Ok(Flight {
                core: core.clone(),
                known: Arc::default(),
                _guard: Arc::new(guard),
            }),
            _ => Err(Failure::Stopped),
        }
    }
}

impl Flight {
    pub(super) fn core(&self) -> &Core {
        &self.core
    }

    fn known(&self) -> Option<Lease> {
        let known = *self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known
            .filter(|known| known.asked_at.elapsed() < KEEPS_ITS_GENERATION)
            .and_then(|known| self.core.leased(known.number))
    }

    pub async fn lease(&self) -> Result<Lease, Failure> {
        if let Some(lease) = self.known() {
            return Ok(lease);
        }
        let asked_at = Instant::now();
        let lease = self.active().await?;
        let number = lease.serving.number;
        *self.known.lock().unwrap_or_else(PoisonError::into_inner) =
            Some(Known { number, asked_at });
        Ok(lease)
    }

    async fn active(&self) -> Result<Lease, Failure> {
        let active = self.core.active_number().await?;
        if let Some(lease) = self.core.leased(active) {
            return Ok(lease);
        }
        let flight = self.clone();
        let around = self.core.around.clone();
        apart(&*around, async move { flight.core.synchronize().await })
            .await
            .map_err(|_| Failure::Stopped)?
    }

    pub async fn works_without(&self, plugin: &str) -> Vec<String> {
        let Ok(lease) = self.lease().await else {
            return Vec::new();
        };
        let found = lease.serving.works_without.get(plugin);
        found.cloned().unwrap_or_default()
    }

    pub async fn absences(&self) -> HashMap<String, Absence> {
        let Ok(lease) = self.lease().await else {
            return HashMap::new();
        };
        let left_out = lease.serving.left_out.iter();
        left_out
            .map(|(app, why)| (app.clone(), why.into()))
            .collect()
    }

    pub async fn handle_http(
        &self,
        plugin: &str,
        caller: acloud_runtime::Caller,
        request: HttpRequest,
    ) -> Result<HttpReply, Failure> {
        let lease = self.lease().await?;
        let cancel = CancellationToken::new();
        self.core
            .handle_http(&lease, plugin, caller, request, cancel)
            .await
    }
}
