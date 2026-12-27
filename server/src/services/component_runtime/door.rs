use std::{future::Future, sync::Arc};

use acloud_apps::ArtifactRef;
use acloud_core::Cloud;
use acloud_core::health::Check;
use acloud_platform::{Border, Host, LiveFeeds, Outward};
use acloud_runtime::ReadyApps;
use tokio::sync::{Mutex, RwLock, watch};

use super::failure::RuntimeFailure;
use super::generations::Status;
use super::parts;
use super::platform::PendingMigration;
use super::running::Core;
use super::surroundings::{Settings, Surroundings};

type StopResult = Result<(), Arc<str>>;

pub(super) enum State {
    Idle,
    Running(Arc<Core>),
    Stopping(watch::Receiver<Option<StopResult>>),
}

#[derive(Clone)]
pub(crate) struct Engine {
    pub(super) state: Arc<Mutex<State>>,
    pub(super) drain: Arc<RwLock<()>>,
    settings: Arc<Settings>,
    surroundings: Arc<dyn Surroundings>,
}

impl Engine {
    pub(crate) fn new(settings: Settings, surroundings: Arc<dyn Surroundings>) -> Self {
        Self {
            state: Arc::new(Mutex::new(State::Idle)),
            drain: Arc::default(),
            settings: Arc::new(settings),
            surroundings,
        }
    }

    pub(crate) async fn start(
        &self,
        cloud: Cloud,
        host: Host,
        live: LiveFeeds,
        border: Border,
        ready: ReadyApps,
    ) -> Result<(), RuntimeFailure> {
        {
            let mut state = self.state.lock().await;
            match &*state {
                State::Running(_) => return Ok(()),
                State::Stopping(_) => return Err(lifecycle("is shutting down")),
                State::Idle => {}
            }
            let around = (self.settings.clone(), self.surroundings.clone());
            let core = Core::start(cloud, host, live, border, ready, around).await?;
            *state = State::Running(Arc::new(core));
        }
        self.preload().await;
        Ok(())
    }

    pub(crate) async fn stop(&self) -> Result<(), RuntimeFailure> {
        let mut result = {
            let _drained = self.drain.write().await;
            let mut state = self.state.lock().await;
            if let State::Stopping(result) = &*state {
                result.clone()
            } else {
                let (done, result) = watch::channel(None);
                let previous = std::mem::replace(&mut *state, State::Stopping(result.clone()));
                if let State::Running(core) = previous {
                    tokio::spawn(async move {
                        let outcome = core.shutdown().await;
                        let _ = done.send(Some(outcome.map_err(|error| error.to_string().into())));
                    });
                } else {
                    let _ = done.send(Some(Ok(())));
                }
                result
            }
        };
        result
            .wait_for(Option::is_some)
            .await
            .map_err(|_| lifecycle("shutdown task ended early"))?
            .as_ref()
            .ok_or_else(|| lifecycle("shutdown result is absent"))?
            .clone()
            .map_err(|error| RuntimeFailure::Lifecycle(error.to_string()))
    }

    pub(crate) async fn keep_parts(&self, outward: Arc<Outward>) {
        if let State::Running(core) = &*self.state.lock().await {
            core.parts.keep(core, outward);
        }
    }

    pub(crate) async fn follow_work<T>(&self, serving: impl Future<Output = T>) -> T {
        let followed = self.flight().await.map(|flight| {
            let core = flight.core();
            (core.rest.clone(), core.services.capabilities.clone())
        });
        let Ok((rest, capabilities)) = followed else {
            return serving.await;
        };
        tokio::pin!(serving);
        tokio::select! {
            served = &mut serving => served,
            () = rest.follow(&capabilities.work) => serving.await,
        }
    }

    pub(crate) async fn deliver_work(&self) -> Result<(), RuntimeFailure> {
        self.flight().await?.deliver_work().await
    }

    pub(crate) async fn status(&self) -> Result<Status, RuntimeFailure> {
        self.flight().await?.core.status().await
    }

    pub(crate) async fn pending(
        &self,
        order: &[ArtifactRef],
    ) -> Result<Vec<PendingMigration>, RuntimeFailure> {
        Ok(self.flight().await?.core.services.pending(order).await?)
    }

    pub(crate) async fn compiler_problem(&self) -> Option<String> {
        match &*self.state.lock().await {
            State::Running(core) => core.runtime.compiler_problem(),
            State::Idle | State::Stopping(_) => None,
        }
    }

    pub(crate) async fn parts_checks(&self, language: &str) -> Vec<Check> {
        let (checks, refused) = match &*self.state.lock().await {
            State::Running(core) => (
                [core.parts.check(), core.parts.certificate_check()],
                core.refused_ports(),
            ),
            _ => return Vec::new(),
        };
        let ports = parts::ports_check(refused, language).await;
        checks.into_iter().flatten().chain(ports).collect()
    }

    async fn preload(&self) {
        let outcome = match self.flight().await {
            Ok(flight) => flight.lease().await.map(drop),
            Err(error) => Err(error),
        };
        match outcome {
            Ok(()) | Err(RuntimeFailure::NoApps | RuntimeFailure::NotServing) => {}
            Err(error) => tracing::error!(%error, "cannot load the active component generation"),
        }
    }
}

fn lifecycle(what: &str) -> RuntimeFailure {
    RuntimeFailure::Lifecycle(format!("component runtime {what}"))
}
