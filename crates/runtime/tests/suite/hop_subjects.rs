use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use acloud_runtime::*;
use async_trait::async_trait;
use tokio_util::sync::CancellationToken;
use wasmtime::{Config, Engine, Store, component};

use crate::{
    fixtures::interface,
    shapes::{self, PAYLOAD, Shape},
    world::{artifact, budget, call, digest},
};

const HOPS_PER_REQUEST: u32 = 9;
const DIRECT_BATCH: u32 = 64;

struct Stamped {
    provider: Provider,
    stamps: Mutex<Vec<Instant>>,
}

#[async_trait]
impl Authorizer for Stamped {
    async fn authorize_entry(&self, _entry: &EntryRequest) -> Result<(), Denial> {
        Ok(())
    }

    async fn authorize(&self, _hop: &HopRequest) -> Result<Provider, Denial> {
        self.stamps.lock().unwrap().push(Instant::now());
        Ok(self.provider.clone())
    }
}

struct Silent;

impl AuditSink for Silent {
    fn record(&self, _hop: HopRecord) {}

    fn record_entry(&self, _entry: EntryRecord) {}
}

pub struct Direct {
    engine: Engine,
    pre: component::InstancePre<()>,
}

impl Direct {
    pub fn new(shape: Shape) -> Self {
        let mut config = Config::new();
        config.consume_fuel(true);
        let engine = Engine::new(&config).unwrap();
        let compiled = component::Component::new(&engine, shapes::linked(shape)).unwrap();
        let pre = component::Linker::<()>::new(&engine)
            .instantiate_pre(&compiled)
            .unwrap();
        Self { engine, pre }
    }

    pub async fn sample(&self) -> (Duration, Duration) {
        let begun = Instant::now();
        let mut store = Store::new(&self.engine, ());
        store.set_fuel(u64::MAX).unwrap();
        let instance = self.pre.instantiate_async(&mut store).await.unwrap();
        let run = instance
            .get_typed_func::<(u32,), (u32,)>(&mut store, "run")
            .unwrap();
        run.call_async(&mut store, (1,)).await.unwrap();
        let first = begun.elapsed();
        let begun = Instant::now();
        run.call_async(&mut store, (DIRECT_BATCH,)).await.unwrap();
        (first, begun.elapsed() / DIRECT_BATCH)
    }
}

pub struct Broker {
    runtime: Runtime,
    authorizer: Arc<Stamped>,
}

impl Broker {
    pub async fn start(shape: Shape) -> Self {
        let (front, back) = (shapes::consumer(shape), shapes::provider(shape));
        let authorizer = Arc::new(Stamped {
            provider: Provider {
                plugin: PluginId::new("b"),
                digest: digest("b", &back),
                export: interface("shape"),
            },
            stamps: Mutex::default(),
        });
        let limits = Limits {
            max_value_bytes: 2 * PAYLOAD as usize,
            ..Limits::default()
        };
        let runtime = Runtime::start(limits, authorizer.clone(), Arc::new(Silent))
            .await
            .unwrap();
        let spec = GenerationSpec {
            id: GenerationId::new("g"),
            artifacts: vec![artifact("a", &front), artifact("b", &back)],
            edges: vec![Edge {
                consumer: PluginId::new("a"),
                interface: interface("shape"),
                provider: PluginId::new("b"),
                export: interface("shape"),
            }],
            unbound: Vec::new(),
            optional: Vec::new(),
            kept: Vec::new(),
        };
        runtime.prepare(spec).await.unwrap();
        Self {
            runtime,
            authorizer,
        }
    }

    pub async fn sample(&self) -> Vec<Duration> {
        self.authorizer.stamps.lock().unwrap().clear();
        let request = call("g", "a", "front", HOPS_PER_REQUEST);
        self.runtime
            .invoke(request, budget(), CancellationToken::new())
            .await
            .unwrap();
        let stamps = self.authorizer.stamps.lock().unwrap();
        stamps.windows(2).map(|pair| pair[1] - pair[0]).collect()
    }

    pub async fn stop(self) {
        self.runtime.shutdown().await.unwrap();
    }
}
