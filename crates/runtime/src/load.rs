use std::sync::Arc;

use bytes::Bytes;
use tokio::time::Instant;
use wash_runtime::{
    engine::{ctx::SharedCtx, workload::ResolvedWorkload},
    host::{Host, HostApi},
    types::{
        Component, LocalResources, Workload, WorkloadStartRequest, WorkloadState,
        WorkloadStopRequest,
    },
    wit::WitInterface,
};
use wasmtime::{
    Store,
    component::{ComponentExportIndex, Instance, InstancePre},
};

use crate::{
    admission,
    broker::{BrokerPlugin, anchor},
    error::{Error, Result},
    limits::Limits,
    platform::{self, PlatformInterface, PlatformProvider},
    ready::{Held, Shelf},
    service::CONNECTIONS,
    shape::{ComponentShape, InterfaceKind, incompatible},
};

pub(crate) struct Loader {
    pub(crate) host: Arc<Host>,
    pub(crate) plugin: Arc<BrokerPlugin>,
    pub(crate) limits: Limits,
    pub(crate) platform: Option<Arc<dyn PlatformProvider>>,
    pub(crate) ready: Option<Arc<Shelf>>,
}

struct Running {
    host: Arc<Host>,
    workload_id: String,
    workload: ResolvedWorkload,
    component_id: Arc<str>,
}

pub(crate) struct Loaded {
    pre: InstancePre<SharedCtx>,
    pub(crate) shape: Arc<ComponentShape>,
    pub(crate) content: blake3::Hash,
    _held: Option<Held>,
    running: Option<Running>,
}

impl Loader {
    pub(crate) async fn load(
        &self,
        workload_id: String,
        bytes: Bytes,
        until: Option<Instant>,
    ) -> Result<Loaded> {
        let imports = admission::scan(&bytes, self.limits.max_component_bytes)?;
        let business = served(&imports, self.offered())?;
        self.plugin.serve(&business);
        let content = blake3::hash(&bytes);
        let handed_over = match &self.ready {
            Some(shelf) => shelf.hand_over(&bytes, until).await?,
            None => None,
        };
        let response = self
            .host
            .workload_start(request(&workload_id, bytes, &business, &self.limits))
            .await
            .map_err(|error| Error::Unavailable(format!("{error:#}")))?;
        let held = handed_over.map(|handed_over| handed_over.held);
        let resolved = self.plugin.take(&workload_id);
        let status = response.workload_status;
        let (Some(workload), true) = (resolved, status.workload_state == WorkloadState::Running)
        else {
            stop(&self.host, workload_id).await;
            return Err(incompatible(status.message));
        };
        match self.describe(&workload).await {
            Ok((component_id, pre, shape)) => Ok(Loaded {
                pre,
                shape: Arc::new(shape),
                content,
                _held: held,
                running: Some(Running {
                    host: self.host.clone(),
                    workload_id,
                    workload,
                    component_id,
                }),
            }),
            Err(error) => {
                drop(workload);
                stop(&self.host, workload_id).await;
                Err(error)
            }
        }
    }

    fn offered(&self) -> &[PlatformInterface] {
        self.platform
            .as_deref()
            .map_or(&[], |provider| provider.interfaces())
    }

    async fn describe(
        &self,
        workload: &ResolvedWorkload,
    ) -> Result<(Arc<str>, InstancePre<SharedCtx>, ComponentShape)> {
        let (component_id, component) = workload
            .components()
            .read()
            .await
            .iter()
            .next()
            .map(|(id, found)| (id.clone(), found.metadata().component().clone()))
            .ok_or_else(|| incompatible("workload has no component"))?;
        let shape =
            admission::inspect(component.engine(), &component, self.limits.max_value_depth)?;
        platform::check_imports(&shape, self.offered())?;
        let pre = workload
            .instantiate_pre(&component_id)
            .await
            .map_err(|error| incompatible(format!("{error:#}")))?;
        Ok((component_id, pre, shape))
    }
}

fn served(imports: &[String], offered: &[PlatformInterface]) -> Result<Vec<String>> {
    imports
        .iter()
        .filter_map(|name| match admission::kind(name) {
            InterfaceKind::Wasi => None,
            InterfaceKind::Platform if offered.iter().any(|known| known.name() == name) => {
                Some(Ok(name.clone()))
            }
            InterfaceKind::Platform => Some(Err(Error::Outdated(format!(
                "{name}: the platform does not offer this interface"
            )))),
            InterfaceKind::Service if name == CONNECTIONS => Some(Ok(name.clone())),
            InterfaceKind::Service => Some(Err(incompatible(format!(
                "{name}: this server does not offer this interface"
            )))),
            InterfaceKind::Business if name.contains(':') && name.contains('@') => {
                Some(Ok(name.clone()))
            }
            InterfaceKind::Business => Some(Err(incompatible(format!(
                "{name}: only versioned interfaces can be imported"
            )))),
        })
        .collect()
}

fn wanted(business: &[String]) -> Vec<WitInterface> {
    let mut wanted: Vec<WitInterface> = vec![WitInterface::from(anchor().as_str())];
    for name in business {
        let interface = WitInterface::from(name.as_str());
        if !wanted.iter_mut().any(|known| known.merge(&interface)) {
            wanted.push(interface);
        }
    }
    wanted
}

fn request(
    workload_id: &str,
    bytes: Bytes,
    business: &[String],
    limits: &Limits,
) -> WorkloadStartRequest {
    let memory_limit_mb = limits.max_store_memory_bytes / (1024 * 1024);
    let component = Component {
        name: "plugin".into(),
        bytes,
        local_resources: LocalResources {
            memory_limit_mb: i32::try_from(memory_limit_mb).unwrap_or(i32::MAX),
            ..Default::default()
        },
        max_concurrency: 1,
        max_invocations: 1,
        pool_size: 0,
        ..Default::default()
    };
    WorkloadStartRequest {
        workload_id: workload_id.to_owned(),
        workload: Workload {
            namespace: "acloud-runtime".into(),
            name: workload_id.to_owned(),
            owner: None,
            annotations: Default::default(),
            service: None,
            plugin_secrets: vec![],
            volumes: vec![],
            host_interfaces: wanted(business),
            components: vec![component],
        },
    }
}

async fn stop(host: &Arc<Host>, workload_id: String) {
    let _stopped = host
        .workload_stop(WorkloadStopRequest { workload_id })
        .await;
}

impl Loaded {
    pub(crate) async fn new_store(&self) -> Result<Store<SharedCtx>> {
        let running = self.running()?;
        running
            .workload
            .new_store(&running.component_id)
            .await
            .map_err(|error| Error::Unavailable(format!("{error:#}")))
    }

    pub(crate) async fn instantiate(
        &self,
        store: &mut Store<SharedCtx>,
    ) -> wasmtime::Result<Instance> {
        self.pre.instantiate_async(store).await
    }

    pub(crate) fn export(
        &self,
        interface: &str,
        function: &str,
    ) -> wasmtime::Result<(ComponentExportIndex, usize)> {
        let component = self.pre.component();
        let results = self
            .shape
            .export(interface)
            .and_then(|found| found.functions.get(function))
            .map(|signature| signature.results.len());
        let index = component
            .get_export_index(None, interface)
            .and_then(|parent| component.get_export_index(Some(&parent), function));
        index
            .zip(results)
            .ok_or_else(|| wasmtime::format_err!("{interface}#{function} is not exported"))
    }

    pub(crate) fn probe(&self) -> Option<Probe> {
        self.running.as_ref().map(|running| Probe {
            components: Arc::downgrade(&running.workload.components()),
        })
    }

    pub(crate) async fn unload(mut self) {
        if let Some(running) = self.running.take() {
            running.stop().await;
        }
    }

    fn running(&self) -> Result<&Running> {
        self.running
            .as_ref()
            .ok_or_else(|| Error::Unavailable("workload is released".into()))
    }
}

impl Running {
    async fn stop(self) {
        drop(self.workload);
        stop(&self.host, self.workload_id).await;
    }
}

impl Drop for Loaded {
    fn drop(&mut self) {
        if let Some(running) = self.running.take()
            && let Ok(handle) = tokio::runtime::Handle::try_current()
        {
            handle.spawn(running.stop());
        }
    }
}

pub struct Probe {
    components: std::sync::Weak<
        tokio::sync::RwLock<
            std::collections::BTreeMap<
                Arc<str>,
                Box<wash_runtime::engine::workload::WorkloadComponent>,
            >,
        >,
    >,
}

impl Probe {
    pub fn is_alive(&self) -> bool {
        self.components.strong_count() > 0
    }
}
