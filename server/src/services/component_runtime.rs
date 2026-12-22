use std::{future::Future, sync::Arc};

use laravel::{Application, foundation::ApplicationBuilder};
use tokio::sync::{Mutex, RwLock, watch};

#[path = "component_runtime_execution.rs"]
mod execution;

use execution::RuntimeHost;
pub(crate) use execution::{ComponentRequest, ComponentResponse, PreparedComponentBinding};

type StopResult = Result<(), Arc<str>>;

enum State {
    Idle,
    Running(Arc<RuntimeHost>),
    Stopping(watch::Receiver<Option<StopResult>>),
}

#[derive(Clone)]
pub(crate) struct ComponentRuntime(Arc<Mutex<State>>, Arc<RwLock<()>>);

impl ComponentRuntime {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(State::Idle)), Arc::new(RwLock::new(())))
    }

    pub(crate) fn register_service(&self, builder: ApplicationBuilder) -> ApplicationBuilder {
        let service = self.clone();
        builder.with_services(move |services| {
            services.instance(service);
        })
    }

    #[cfg(test)]
    pub(crate) fn register(&self, builder: ApplicationBuilder) -> ApplicationBuilder {
        self.register_service(builder)
            .booted(|container| async move { container.resolve::<Self>().await?.start().await })
    }

    pub(crate) async fn start(&self) -> laravel::Result<()> {
        let mut state = self.0.lock().await;
        match &*state {
            State::Running(_) => return Ok(()),
            State::Stopping(_) => {
                return Err(laravel::Error::msg("component runtime is shutting down"));
            }
            State::Idle => {}
        }
        let host = RuntimeHost::start().await.map_err(runtime_error)?;
        *state = State::Running(Arc::new(host));
        Ok(())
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
                match previous {
                    State::Running(host) => {
                        tokio::spawn(async move {
                            let outcome = host
                                .host
                                .clone()
                                .stop()
                                .await
                                .map_err(|error| error.to_string().into());
                            let _ = done.send(Some(outcome));
                        });
                    }
                    State::Idle => {
                        let _ = done.send(Some(Ok(())));
                    }
                    State::Stopping(_) => {
                        return Err(laravel::Error::msg(
                            "component runtime shutdown is already owned",
                        ));
                    }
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

    pub(crate) async fn prepare(
        &self,
        provider: bytes::Bytes,
        consumer: bytes::Bytes,
        interface: String,
    ) -> anyhow::Result<PreparedComponentBinding> {
        let flight = self.1.clone().read_owned().await;
        let runtime = self.running().await?;
        tokio::task::spawn_blocking(move || {
            let _flight = flight;
            runtime.prepare(provider, consumer, &interface)
        })
        .await?
    }

    pub(crate) async fn preflight(&self, binding: PreparedComponentBinding) -> anyhow::Result<()> {
        let flight = self.1.clone().read_owned().await;
        let runtime = self.running().await?;
        tokio::spawn(async move {
            let _flight = flight;
            runtime.preflight(&binding).await
        })
        .await?
    }

    pub(crate) async fn invoke<F, Fut>(
        &self,
        binding: PreparedComponentBinding,
        request: ComponentRequest,
        authorize: F,
    ) -> anyhow::Result<ComponentResponse>
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<()>> + Send,
    {
        let flight = self.1.clone().read_owned().await;
        let runtime = self.running().await?;
        let (alive, cancelled) = tokio::sync::oneshot::channel::<()>();
        let result = tokio::spawn(async move {
            let _flight = flight;
            runtime
                .invoke(&binding, request, authorize, cancelled)
                .await
        })
        .await;
        drop(alive);
        result?
    }

    async fn running(&self) -> anyhow::Result<Arc<RuntimeHost>> {
        match &*self.0.lock().await {
            State::Running(host) => Ok(host.clone()),
            _ => anyhow::bail!("component runtime is not running"),
        }
    }

    pub(crate) async fn run<T>(
        &self,
        app: &Application,
        serve_and_drain: impl Future<Output = laravel::Result<T>>,
    ) -> laravel::Result<T> {
        let outcome = match app.boot().await {
            Ok(()) => match self.start().await {
                Ok(()) => serve_and_drain.await,
                Err(error) => Err(error),
            },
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
}

fn runtime_error(error: impl Into<anyhow::Error>) -> laravel::Error {
    laravel::Error::new(500, error.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::Weak, time::Duration};
    use wash_runtime::host::Host;

    const WAIT: Duration = Duration::from_secs(30);

    #[tokio::test]
    async fn boot_shares_one_host_until_drained_then_stops_it_once() -> laravel::Result<()> {
        let runtime = ComponentRuntime::new();
        let app = runtime.register(test_builder()).create();
        assert!(matches!(&*runtime.0.lock().await, State::Idle));
        let (entered, draining) = tokio::sync::oneshot::channel();
        let (finish, drained) = tokio::sync::oneshot::channel();
        let (weak, ()) = tokio::join!(
            runtime.run(&app, async {
                let resolved = app.resolve::<ComponentRuntime>().await;
                let resolved: &ComponentRuntime = &resolved;
                assert!(Arc::ptr_eq(&runtime.0, &resolved.0));
                let first = host(resolved).await;
                app.boot().await?;
                let again = app.resolve::<ComponentRuntime>().await;
                assert!(Arc::ptr_eq(&first, &host(&again).await));
                let weak = Arc::downgrade(&first);
                drop(first);
                entered.send(()).expect("drain observer must be alive");
                drained.await.expect("drain must finish before shutdown");
                Ok(weak)
            }),
            async {
                draining.await.expect("serve must enter drain");
                assert!(matches!(&*runtime.0.lock().await, State::Running(_)));
                finish.send(()).expect("serve must still be draining");
            },
        );
        let weak = weak?;
        assert_stopped(&runtime, weak).await?;
        Ok(())
    }

    #[tokio::test]
    async fn failed_serve_and_late_boot_error_still_stop_the_host() -> laravel::Result<()> {
        let runtime = ComponentRuntime::new();
        let app = runtime.register(test_builder()).create();
        let error = runtime
            .run(&app, async {
                assert!(matches!(&*runtime.0.lock().await, State::Running(_)));
                Err::<(), _>(laravel::Error::msg("serve failed"))
            })
            .await
            .expect_err("serving failed");
        assert!(error.to_string().contains("serve failed"));
        runtime.stop().await?;

        let runtime = ComponentRuntime::new();
        let app = runtime
            .register(test_builder())
            .booted(|container| async move {
                assert!(matches!(
                    &*container
                        .resolve::<ComponentRuntime>()
                        .await?
                        .0
                        .lock()
                        .await,
                    State::Running(_)
                ));
                Err::<(), _>(laravel::Error::msg("late boot failed"))
            })
            .create();
        let error = runtime
            .run::<()>(&app, async { panic!("failed boot entered serve") })
            .await
            .expect_err("boot failed");
        assert!(error.to_string().contains("late boot failed"));
        runtime.stop().await?;
        assert!(runtime.start().await.is_err());
        Ok(())
    }

    fn test_builder() -> ApplicationBuilder {
        Application::configure()
            .replace_env(laravel::config::Env::default())
            .with_envs([
                ("DATABASE_URL", "postgres://never-connected"),
                ("DATA_DIR", "never-created"),
            ])
    }

    async fn host(runtime: &ComponentRuntime) -> Arc<Host> {
        match &*runtime.0.lock().await {
            State::Running(host) => host.host.clone(),
            _ => panic!("host is not running"),
        }
    }

    async fn assert_stopped(runtime: &ComponentRuntime, host: Weak<Host>) -> laravel::Result<()> {
        tokio::time::timeout(WAIT, async {
            tokio::try_join!(runtime.stop(), runtime.stop())
        })
        .await
        .expect("shutdown did not complete")?;
        assert!(host.upgrade().is_none());
        assert!(runtime.start().await.is_err());
        Ok(())
    }
}
