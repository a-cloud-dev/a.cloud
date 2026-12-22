use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
};

use async_trait::async_trait;
use wash_runtime::{
    engine::workload::{ResolvedWorkload, WorkloadItem},
    plugin::{HostPlugin, WitInterfaces},
    wit::{WitInterface, WitWorld},
};
use wasmtime::component::types::ComponentItem;

use crate::{
    admission::{self, RESERVED_PREFIX},
    hop::{self, Import},
    platform,
    shape::InterfaceKind,
    state::Core,
};

pub(crate) fn anchor() -> String {
    format!("{RESERVED_PREFIX}anchor@1.0.0")
}

pub(crate) struct BrokerPlugin {
    core: Weak<Core>,
    interfaces: Mutex<HashSet<String>>,
    resolved: Mutex<HashMap<String, ResolvedWorkload>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl BrokerPlugin {
    pub(crate) fn new(core: &Arc<Core>) -> Self {
        Self {
            core: Arc::downgrade(core),
            interfaces: Mutex::new(HashSet::from([anchor()])),
            resolved: Mutex::default(),
        }
    }

    pub(crate) fn serve(&self, names: &[String]) {
        locked(&self.interfaces).extend(names.iter().cloned());
    }

    pub(crate) fn take(&self, workload_id: &str) -> Option<ResolvedWorkload> {
        locked(&self.resolved).remove(workload_id)
    }
}

#[async_trait]
impl HostPlugin for BrokerPlugin {
    fn id(&self) -> &'static str {
        "acloud-broker"
    }

    fn world(&self) -> WitWorld {
        WitWorld {
            imports: locked(&self.interfaces)
                .iter()
                .map(|name| WitInterface::from(name.as_str()))
                .collect(),
            exports: HashSet::new(),
        }
    }

    async fn on_workload_item_bind<'a>(
        &self,
        item: &mut WorkloadItem<'a>,
        _interfaces: WitInterfaces<'_>,
    ) -> anyhow::Result<()> {
        let component = item.component().clone();
        let engine = component.engine().clone();
        for (name, imported) in component.component_type().imports(&engine) {
            let ComponentItem::ComponentInstance(instance) = imported.ty else {
                continue;
            };
            let kind = admission::kind(name);
            if kind == InterfaceKind::Wasi {
                continue;
            }
            let mut linker = item.linker()?.instance(name)?;
            for (function, export) in instance.exports(&engine) {
                if !matches!(export.ty, ComponentItem::ComponentFunc(_)) {
                    continue;
                }
                let core = self.core.clone();
                let import = Arc::new(Import {
                    interface: name.into(),
                    function: function.into(),
                });
                linker.func_new_async(function, move |store, _, params, results| {
                    let core = core.clone();
                    let import = import.clone();
                    Box::new(async move {
                        let core = core
                            .upgrade()
                            .ok_or_else(|| wasmtime::format_err!("runtime is gone"))?;
                        if kind == InterfaceKind::Platform {
                            platform::dispatch(core, store, import, params, results).await
                        } else {
                            hop::dispatch(core, store, import, params, results).await
                        }
                    })
                })?;
            }
        }
        Ok(())
    }

    async fn on_workload_resolved(
        &self,
        workload: &ResolvedWorkload,
        _component_id: &str,
    ) -> anyhow::Result<()> {
        locked(&self.resolved).insert(workload.id().to_owned(), workload.clone());
        Ok(())
    }

    async fn on_workload_unbind(
        &self,
        workload_id: &str,
        _interfaces: WitInterfaces<'_>,
    ) -> anyhow::Result<()> {
        locked(&self.resolved).remove(workload_id);
        Ok(())
    }
}
