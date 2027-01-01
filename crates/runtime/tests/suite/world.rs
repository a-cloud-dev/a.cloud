use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use acloud_runtime::*;
use async_trait::async_trait;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

use crate::fixtures::interface;

#[derive(Default)]
struct Rules {
    bindings: HashMap<(GenerationId, PluginId, String), Provider>,
    allowed: Option<usize>,
    denied_users: Vec<Identity>,
    revoked: Vec<PluginId>,
    seen: Vec<HopRequest>,
    entries: Vec<EntryRequest>,
}

pub struct Hold {
    pub reached: Semaphore,
    pub release: Semaphore,
}

#[derive(Default)]
pub struct TestAuthorizer {
    rules: Mutex<Rules>,
    hold: Mutex<Option<(PluginId, Arc<Hold>)>>,
}

impl TestAuthorizer {
    pub fn allow_only(&self, count: usize) {
        self.rules.lock().unwrap().allowed = Some(count);
    }

    pub fn deny_user(&self, identity: Identity) {
        self.rules.lock().unwrap().denied_users.push(identity);
    }

    pub fn revoke(&self, plugin: &str) {
        self.rules
            .lock()
            .unwrap()
            .revoked
            .push(PluginId::new(plugin));
    }

    pub fn entries(&self) -> Vec<EntryRequest> {
        self.rules.lock().unwrap().entries.clone()
    }

    pub fn override_binding(&self, generation: &str, consumer: &str, name: &str, to: Provider) {
        let key = (
            GenerationId::new(generation),
            PluginId::new(consumer),
            interface(name),
        );
        self.rules.lock().unwrap().bindings.insert(key, to);
    }

    pub fn seen(&self) -> Vec<HopRequest> {
        self.rules.lock().unwrap().seen.clone()
    }

    pub fn hold_consumer(&self, consumer: &str) -> Arc<Hold> {
        let hold = Arc::new(Hold {
            reached: Semaphore::new(0),
            release: Semaphore::new(0),
        });
        *self.hold.lock().unwrap() = Some((PluginId::new(consumer), hold.clone()));
        hold
    }

    fn decide(&self, hop: &HopRequest) -> Result<Provider, Denial> {
        let mut rules = self.rules.lock().unwrap();
        rules.seen.push(hop.clone());
        if rules.denied_users.contains(&hop.caller.identity) {
            return Err(Denial::new("user is not permitted"));
        }
        if let Some(left) = rules.allowed.as_mut() {
            *left = left.checked_sub(1).ok_or(Denial::new("grant revoked"))?;
        }
        let key = (
            hop.generation.clone(),
            hop.consumer.clone(),
            hop.interface.clone(),
        );
        rules
            .bindings
            .get(&key)
            .cloned()
            .ok_or_else(|| Denial::unavailable("no grant"))
    }
}

#[async_trait]
impl Authorizer for TestAuthorizer {
    async fn authorize_entry(&self, entry: &EntryRequest) -> Result<(), Denial> {
        let mut rules = self.rules.lock().unwrap();
        rules.entries.push(entry.clone());
        if rules.revoked.contains(&entry.plugin) {
            return Err(Denial::new("plugin revoked"));
        }
        Ok(())
    }

    async fn authorize(&self, hop: &HopRequest) -> Result<Provider, Denial> {
        let hold = self
            .hold
            .lock()
            .unwrap()
            .as_ref()
            .filter(|(consumer, _)| *consumer == hop.consumer)
            .map(|(_, hold)| hold.clone());
        if let Some(hold) = hold {
            hold.reached.add_permits(1);
            hold.release.acquire().await.unwrap().forget();
        }
        self.decide(hop)
    }
}

#[derive(Default)]
pub struct TestAudit {
    hops: Mutex<Vec<HopRecord>>,
    entries: Mutex<Vec<EntryRecord>>,
}

impl TestAudit {
    pub fn records(&self) -> Vec<HopRecord> {
        self.hops.lock().unwrap().clone()
    }

    pub fn entries(&self) -> Vec<EntryRecord> {
        self.entries.lock().unwrap().clone()
    }
}

impl AuditSink for TestAudit {
    fn record(&self, hop: HopRecord) {
        self.hops.lock().unwrap().push(hop);
    }

    fn record_entry(&self, entry: EntryRecord) {
        self.entries.lock().unwrap().push(entry);
    }
}

pub fn digest(plugin: &str, bytes: &[u8]) -> Digest {
    Digest::new(format!("{plugin}-{}", blake3::hash(bytes).to_hex()))
}

pub fn artifact(plugin: &str, bytes: &[u8]) -> Artifact {
    Artifact {
        plugin: PluginId::new(plugin),
        digest: digest(plugin, bytes),
        bytes: bytes.to_vec().into(),
    }
}

pub fn caller(user: &str) -> Caller {
    Caller {
        scope: Scope::new("workspace"),
        tenant: TenantId::new("tenant"),
        zone: Zone::new("zone"),
        identity: Identity::User(user.into()),
        read_only: false,
        is_guest: false,
        address: None,
        by_hand: None,
        agent_key: None,
        is_unattended: false,
    }
}

pub fn budget() -> Budget {
    Budget {
        timeout: Duration::from_secs(20),
        fuel: 500_000_000,
        value_bytes: None,
    }
}

pub fn call(generation: &str, plugin: &str, export: &str, x: u32) -> Call {
    Call {
        generation: GenerationId::new(generation),
        plugin: PluginId::new(plugin),
        interface: interface(export),
        function: "run".into(),
        args: vec![Val::U32(x)],
        caller: caller("ada"),
        files: Vec::new(),
    }
}

pub struct World {
    pub runtime: Runtime,
    pub authorizer: Arc<TestAuthorizer>,
    pub audit: Arc<TestAudit>,
}

impl World {
    pub async fn new(limits: Limits) -> Arc<Self> {
        let authorizer = Arc::new(TestAuthorizer::default());
        let audit = Arc::new(TestAudit::default());
        let runtime = Runtime::start(limits, authorizer.clone(), audit.clone())
            .await
            .unwrap();
        Arc::new(Self {
            runtime,
            authorizer,
            audit,
        })
    }

    pub async fn default() -> Arc<Self> {
        Self::new(Limits::default()).await
    }

    pub async fn prepare(
        &self,
        generation: &str,
        plugins: &[(&str, &[u8])],
        edges: &[(&str, &str, &str)],
    ) -> acloud_runtime::Result<Vec<PreparedPlugin>> {
        for (consumer, name, provider) in edges {
            let bytes = plugins.iter().find(|(plugin, _)| plugin == provider);
            if let Some((_, bytes)) = bytes {
                let to = Provider {
                    plugin: PluginId::new(*provider),
                    digest: digest(provider, bytes),
                    export: interface(name),
                };
                self.authorizer
                    .override_binding(generation, consumer, name, to);
            }
        }
        self.runtime
            .prepare(GenerationSpec {
                id: GenerationId::new(generation),
                artifacts: plugins
                    .iter()
                    .map(|(plugin, bytes)| artifact(plugin, bytes))
                    .collect(),
                edges: edges
                    .iter()
                    .map(|(consumer, name, provider)| Edge {
                        consumer: PluginId::new(*consumer),
                        interface: interface(name),
                        provider: PluginId::new(*provider),
                        export: interface(name),
                    })
                    .collect(),
                unbound: Vec::new(),
                optional: Vec::new(),
                kept: Vec::new(),
            })
            .await
    }

    pub async fn run(&self, call: Call) -> acloud_runtime::Result<Reply> {
        self.runtime
            .invoke(call, budget(), CancellationToken::new())
            .await
    }

    pub async fn number(&self, call: Call) -> acloud_runtime::Result<u32> {
        let reply = self.run(call).await?;
        match reply.results.as_slice() {
            [Val::U32(value)] => Ok(*value),
            other => panic!("unexpected results {other:?}"),
        }
    }
}
