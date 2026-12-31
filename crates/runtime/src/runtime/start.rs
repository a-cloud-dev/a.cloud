use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use super::Runtime;
use crate::{
    audit::AuditSink,
    auth::Authorizer,
    broker::BrokerPlugin,
    engine,
    error::Result,
    limits::Limits,
    load::Loader,
    platform::PlatformProvider,
    pool::Pool,
    ready::{Handed, ReadyApps, Shelf},
    state::Core,
};

impl Runtime {
    pub fn give_whole_server(&self, apps: &BTreeSet<String>) {
        let changed = self.core.roomy.set(apps);
        self.core.shares.begin_anew(&changed);
        self.core.gate.look_again();
    }

    pub async fn start(
        limits: Limits,
        authorizer: Arc<dyn Authorizer>,
        audit: Arc<dyn AuditSink>,
    ) -> Result<Self> {
        Self::launch(limits, authorizer, audit, None, None).await
    }

    pub async fn start_with_platform(
        limits: Limits,
        authorizer: Arc<dyn Authorizer>,
        audit: Arc<dyn AuditSink>,
        platform: Arc<dyn PlatformProvider>,
    ) -> Result<Self> {
        Self::launch(limits, authorizer, audit, Some(platform), None).await
    }

    pub async fn start_with_ready_apps(
        limits: Limits,
        authorizer: Arc<dyn Authorizer>,
        audit: Arc<dyn AuditSink>,
        platform: Arc<dyn PlatformProvider>,
        ready: ReadyApps,
    ) -> Result<Self> {
        Self::launch(limits, authorizer, audit, Some(platform), Some(ready)).await
    }

    pub fn compiler_problem(&self) -> Option<String> {
        self.ready.as_ref()?.problem()
    }

    pub fn preparations_ended(&self) -> u64 {
        self.ready.as_ref().map_or(0, |shelf| shelf.ended())
    }

    async fn launch(
        limits: Limits,
        authorizer: Arc<dyn Authorizer>,
        audit: Arc<dyn AuditSink>,
        platform: Option<Arc<dyn PlatformProvider>>,
        ready: Option<ReadyApps>,
    ) -> Result<Self> {
        let core = Arc::new(Core::new(
            limits.clone(),
            authorizer,
            audit,
            platform.clone(),
        ));
        let plugin = Arc::new(BrokerPlugin::new(&core));
        let handed: Arc<Handed> = Arc::default();
        let engine = engine::engine(&limits, Arc::clone(&handed))?;
        let ready = ready.map(|apps| Shelf::open(apps, engine.inner().clone(), handed.clone()));
        let host = engine::host(engine, plugin.clone()).await?;
        let pool = Pool::new(Loader {
            host: host.clone(),
            plugin,
            limits,
            platform,
            ready: ready.clone(),
        });
        Ok(Self {
            core,
            pool,
            host,
            ready,
            handed,
            generations: Mutex::default(),
        })
    }
}
