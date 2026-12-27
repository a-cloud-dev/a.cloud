use std::{future::Future, sync::Arc};

use acloud_apps::ArtifactRef;
use acloud_core::Cloud;
use acloud_core::health::Check;
use acloud_platform::{Border, Host, LiveFeeds, Outward};
use acloud_runtime::ReadyApps;
use laravel::{Application, foundation::ApplicationBuilder};
use tokio::sync::{Mutex, RwLock, watch};

mod agenda;
mod answer;
mod around;
mod audit;
mod authority;
mod badges;
mod changes;
mod engine;
mod failure;
mod flight;
mod generations;
mod headers;
mod held_rooms;
mod install;
mod installations;
mod members;
mod newly_ready;
mod page;
mod page_files;
mod page_wire;
mod parts;
mod platform;
mod serve;
mod surroundings;
mod tools;
mod wire;
mod work;

use around::Around;
use surroundings::Surroundings;

pub(crate) use held_rooms::{Decided, Place, StreamPlace};

pub(crate) use agenda::AgendaItem;
pub(crate) use answer::{
    Asked as PageAsked, PageAnswer, Presentation, ShownFile, ShownPage, Source, Watched,
    logo_address,
};
use engine::Engine;
pub(crate) use failure::RuntimeFailure;
pub(crate) use flight::Flight;
pub(crate) use generations::{Status, Switch, Target};
pub(crate) use headers::{RefusedResponse, forwarded_headers, response_headers};
pub(crate) use installations::{Asked, Installation, Installations, Outcome, Verdict, within};
pub(crate) use page::{Unheld, Visitor};
pub(crate) use page_wire::PageVisit;
pub(crate) use platform::{PendingMigration, SchemaFailure};
pub(crate) use serve::{Content, ServedReply, ServedRequest};
pub(crate) use tools::ToolFailure;
pub(crate) use wire::{Answer, HttpReply, HttpRequest};

type StopResult = Result<(), Arc<str>>;

enum State {
    Idle,
    Running(Arc<Engine>),
    Stopping(watch::Receiver<Option<StopResult>>),
}

#[derive(Clone)]
pub(crate) struct ComponentRuntime(
    Arc<Mutex<State>>,
    Arc<RwLock<()>>,
    Installations,
    Arc<Around>,
);

impl ComponentRuntime {
    pub(crate) fn new() -> Self {
        Self(
            Arc::new(Mutex::new(State::Idle)),
            Arc::new(RwLock::new(())),
            Installations::default(),
            Arc::default(),
        )
    }

    pub(crate) fn installations(&self) -> &Installations {
        &self.2
    }

    pub(crate) fn register(&self, builder: ApplicationBuilder) -> ApplicationBuilder {
        let service = self.clone();
        builder.with_services(move |services| {
            services.instance(service);
            services.singleton(async |app| Ok(around::host(&*app.resolve::<Cloud>().await?)));
        })
    }

    pub(crate) async fn start(
        &self,
        cloud: Cloud,
        host: Host,
        live: LiveFeeds,
        border: Border,
        ready: ReadyApps,
    ) -> laravel::Result<()> {
        {
            let mut state = self.0.lock().await;
            match &*state {
                State::Running(_) => return Ok(()),
                State::Stopping(_) => {
                    return Err(laravel::Error::msg("component runtime is shutting down"));
                }
                State::Idle => {}
            }
            let around = (around::settings(), self.3.clone() as Arc<dyn Surroundings>);
            let engine = Engine::start(cloud, host, live, border, ready, around)
                .await
                .map_err(|error| laravel::Error::msg(error.to_string()))?;
            *state = State::Running(Arc::new(engine));
        }
        self.preload().await;
        Ok(())
    }

    pub(crate) async fn status(&self) -> Result<Status, RuntimeFailure> {
        self.flight().await?.engine.status().await
    }

    pub(crate) async fn pending(
        &self,
        order: &[ArtifactRef],
    ) -> Result<Vec<PendingMigration>, RuntimeFailure> {
        Ok(self.flight().await?.engine.services.pending(order).await?)
    }

    pub(crate) async fn compiler_problem(&self) -> Option<String> {
        match &*self.0.lock().await {
            State::Running(engine) => engine.runtime.compiler_problem(),
            State::Idle | State::Stopping(_) => None,
        }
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

    pub(crate) async fn keep_parts(&self, app: &Application) {
        if let State::Running(engine) = &*self.0.lock().await {
            let outward = app.resolve::<Outward>().await;
            self.3.attach(app);
            engine.parts.keep(engine, outward.into());
        }
    }

    pub(crate) async fn parts_checks(&self, language: &str) -> Vec<Check> {
        let (checks, refused) = match &*self.0.lock().await {
            State::Running(engine) => (
                [engine.parts.check(), engine.parts.certificate_check()],
                engine.refused_ports(),
            ),
            _ => return Vec::new(),
        };
        let ports = parts::ports_check(refused, language).await;
        checks.into_iter().flatten().chain(ports).collect()
    }

    pub(crate) async fn stop(&self) -> laravel::Result<()> {
        let mut result = {
            let _drained = self.1.write().await;
            let mut state = self.0.lock().await;
            if let State::Stopping(result) = &*state {
                result.clone()
            } else {
                let (done, result) = watch::channel(None);
                let previous = std::mem::replace(&mut *state, State::Stopping(result.clone()));
                if let State::Running(engine) = previous {
                    tokio::spawn(async move {
                        let outcome = engine.shutdown().await;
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
            .map_err(|_| laravel::Error::msg("component runtime shutdown task ended early"))?
            .as_ref()
            .ok_or_else(|| laravel::Error::msg("component runtime shutdown result is absent"))?
            .clone()
            .map_err(|error| laravel::Error::msg(error.to_string()))
    }

    pub(crate) async fn run<T>(
        &self,
        app: &Application,
        serve_and_drain: impl Future<Output = laravel::Result<T>>,
    ) -> laravel::Result<T> {
        let outcome = match self.boot_and_start(app).await {
            Ok(()) => {
                self.keep_parts(app).await;
                self.following_work(serve_and_drain).await
            }
            Err(error) => Err(error),
        };
        match (outcome, self.stop().await) {
            (Ok(value), Ok(())) => Ok(value),
            (Err(error), Ok(())) | (Ok(_), Err(error)) => Err(error),
            (Err(error), Err(shutdown)) => Err(laravel::Error::msg(format!(
                "{error}; component runtime shutdown also failed: {shutdown}"
            ))),
        }
    }

    async fn following_work<T>(&self, serving: impl Future<Output = T>) -> T {
        let followed = self.flight().await.map(|flight| {
            let engine = flight.engine();
            (engine.rest.clone(), engine.services.capabilities.clone())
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

    async fn boot_and_start(&self, app: &Application) -> laravel::Result<()> {
        app.boot().await?;
        let cloud = app.resolve::<Cloud>().await;
        let host = app.resolve::<Host>().await;
        let live = app.resolve::<LiveFeeds>().await;
        let border = app.resolve::<Border>().await;
        let ready = app.resolve::<ReadyApps>().await;
        self.start(
            (*cloud).clone(),
            (*host).clone(),
            (*live).clone(),
            (*border).clone(),
            (*ready).clone(),
        )
        .await
    }
}
