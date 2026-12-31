use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use tokio::sync::Notify;

use crate::{
    error::{Error, Limit, Result},
    limits::Limits,
    roomy::Roomy,
    types::{PluginId, TenantId},
};

#[derive(Default)]
struct Counts {
    running: usize,
    queued: usize,
    tenants: HashMap<TenantId, usize>,
    queued_tenants: HashMap<TenantId, usize>,
    queued_plugins: HashMap<PluginId, usize>,
    places: HashMap<PluginId, usize>,
    plugins: HashMap<PluginId, usize>,
}

fn add<K: std::hash::Hash + Eq + Clone>(map: &mut HashMap<K, usize>, key: &K) {
    *map.entry(key.clone()).or_default() += 1;
}

fn remove<K: std::hash::Hash + Eq>(map: &mut HashMap<K, usize>, key: &K) {
    if let Some(count) = map.get_mut(key) {
        *count -= 1;
        if *count == 0 {
            map.remove(key);
        }
    }
}

fn count<K: std::hash::Hash + Eq>(map: &HashMap<K, usize>, key: &K) -> usize {
    map.get(key).copied().unwrap_or(0)
}

pub(crate) struct Gate {
    limits: Limits,
    roomy: Roomy,
    counts: Mutex<Counts>,
    released: Notify,
}

impl Gate {
    pub(crate) fn new(limits: Limits, roomy: Roomy) -> Arc<Self> {
        Arc::new(Self {
            limits,
            roomy,
            counts: Mutex::default(),
            released: Notify::new(),
        })
    }

    pub(crate) fn look_again(&self) {
        self.released.notify_waiters();
    }

    pub(crate) fn running(&self) -> usize {
        self.counts().running
    }

    pub(crate) fn queued(&self) -> usize {
        self.counts().queued
    }

    pub(crate) async fn enter(
        self: &Arc<Self>,
        tenant: &TenantId,
        plugin: &PluginId,
    ) -> Result<RootPermit> {
        let mut waiting = None;
        loop {
            let released = self.released.notified();
            tokio::pin!(released);
            released.as_mut().enable();
            {
                let mut counts = self.counts();
                match self.blocked(&counts, tenant, plugin) {
                    None => {
                        counts.running += 1;
                        add(&mut counts.tenants, tenant);
                        add(&mut counts.places, plugin);
                        add(&mut counts.plugins, plugin);
                        break;
                    }
                    Some(limit) if waiting.is_none() => {
                        self.join_queue(&mut counts, (tenant, plugin), limit)?;
                        waiting = Some(Waiting {
                            gate: self.clone(),
                            tenant: tenant.clone(),
                            plugin: plugin.clone(),
                        });
                    }
                    Some(_) => {}
                }
            }
            released.await;
        }
        drop(waiting);
        Ok(RootPermit {
            gate: self.clone(),
            tenant: tenant.clone(),
            plugin: plugin.clone(),
        })
    }

    pub(crate) fn enter_nested(self: &Arc<Self>, plugin: &PluginId) -> Result<PluginPermit> {
        let mut counts = self.counts();
        if count(&counts.plugins, plugin) >= self.limits.max_concurrent_per_plugin {
            return Err(Error::Overloaded(Limit::Plugin));
        }
        add(&mut counts.plugins, plugin);
        Ok(PluginPermit {
            gate: self.clone(),
            plugin: plugin.clone(),
        })
    }

    fn blocked(&self, counts: &Counts, tenant: &TenantId, plugin: &PluginId) -> Option<Limit> {
        if counts.running >= self.limits.max_concurrent_calls {
            Some(Limit::Global)
        } else if count(&counts.tenants, tenant) >= self.limits.max_concurrent_per_tenant {
            Some(Limit::Tenant)
        } else if count(&counts.places, plugin) >= self.places_of(plugin)
            || count(&counts.plugins, plugin) >= self.limits.max_concurrent_per_plugin
        {
            Some(Limit::Plugin)
        } else {
            None
        }
    }

    fn places_of(&self, plugin: &PluginId) -> usize {
        if self.roomy.has(plugin) {
            self.limits.max_concurrent_per_plugin
        } else {
            self.limits.max_places_per_plugin
        }
    }

    fn join_queue(
        &self,
        counts: &mut Counts,
        (tenant, plugin): (&TenantId, &PluginId),
        limit: Limit,
    ) -> Result<()> {
        if self.limits.max_queued_calls == 0 || self.limits.max_queued_per_tenant == 0 {
            return Err(Error::Overloaded(limit));
        }
        if counts.queued >= self.limits.max_queued_calls
            || count(&counts.queued_tenants, tenant) >= self.limits.max_queued_per_tenant
            || count(&counts.queued_plugins, plugin) >= self.limits.max_queued_per_plugin
        {
            return Err(Error::Overloaded(Limit::Queue));
        }
        counts.queued += 1;
        add(&mut counts.queued_tenants, tenant);
        add(&mut counts.queued_plugins, plugin);
        Ok(())
    }

    fn counts(&self) -> MutexGuard<'_, Counts> {
        self.counts.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Waiting {
    gate: Arc<Gate>,
    tenant: TenantId,
    plugin: PluginId,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        let mut counts = self.gate.counts();
        counts.queued -= 1;
        remove(&mut counts.queued_tenants, &self.tenant);
        remove(&mut counts.queued_plugins, &self.plugin);
    }
}

pub(crate) struct RootPermit {
    gate: Arc<Gate>,
    tenant: TenantId,
    plugin: PluginId,
}

impl Drop for RootPermit {
    fn drop(&mut self) {
        {
            let mut counts = self.gate.counts();
            counts.running -= 1;
            remove(&mut counts.tenants, &self.tenant);
            remove(&mut counts.places, &self.plugin);
            remove(&mut counts.plugins, &self.plugin);
        }
        self.gate.released.notify_waiters();
    }
}

pub(crate) struct PluginPermit {
    gate: Arc<Gate>,
    plugin: PluginId,
}

impl Drop for PluginPermit {
    fn drop(&mut self) {
        remove(&mut self.gate.counts().plugins, &self.plugin);
        self.gate.released.notify_waiters();
    }
}
