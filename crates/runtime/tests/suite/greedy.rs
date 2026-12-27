use std::{hint::black_box, sync::Arc};

use acloud_runtime::*;
use async_trait::async_trait;
use tokio::{sync::Semaphore, task::JoinSet};
use tokio_util::sync::CancellationToken;

use crate::{
    fixtures::{self, interface},
    world::{artifact, budget, call, digest},
};

const APPS: usize = 16;
const APPS_WITHIN_HALF_A_GIB: usize = 8;
const PAGES_EACH: u32 = 63 * 16;
const OWN_BYTES_OF_THE_SERVER: usize = 100 * 1024 * 1024;

struct Holding {
    provider: Provider,
    arrived: Semaphore,
    release: Semaphore,
}

#[async_trait]
impl Authorizer for Holding {
    async fn authorize_entry(&self, _entry: &EntryRequest) -> Result<(), Denial> {
        Ok(())
    }

    async fn authorize(&self, _hop: &HopRequest) -> Result<Provider, Denial> {
        self.arrived.add_permits(1);
        let _held = self.release.acquire().await;
        Ok(self.provider.clone())
    }
}

struct Silent;

impl AuditSink for Silent {
    fn record(&self, _hop: HopRecord) {}

    fn record_entry(&self, _entry: EntryRecord) {}
}

fn names() -> Vec<String> {
    (0..APPS).map(|number| format!("greedy-{number}")).collect()
}

fn generation(greedy: &[u8], back: &[u8]) -> GenerationSpec {
    let names = names();
    let artifacts = names.iter().map(|name| artifact(name, greedy));
    let edges = names.iter().map(|name| Edge {
        consumer: PluginId::new(name.as_str()),
        interface: interface("back"),
        provider: PluginId::new("back"),
        export: interface("back"),
    });
    GenerationSpec {
        id: GenerationId::new("g"),
        edges: edges.collect(),
        artifacts: artifacts.chain([artifact("back", back)]).collect(),
        unbound: Vec::new(),
        optional: Vec::new(),
        kept: Vec::new(),
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a container with 1 GiB of memory"]
async fn greedy_apps_at_once_are_refused_before_the_kernel_ends_the_server() {
    let own = black_box(vec![1_u8; OWN_BYTES_OF_THE_SERVER]);
    let back = fixtures::plus("back", 1);
    let greedy = fixtures::fill_then_relay("front", "back", PAGES_EACH);
    let holding = Arc::new(Holding {
        provider: Provider {
            plugin: PluginId::new("back"),
            digest: digest("back", &back),
            export: interface("back"),
        },
        arrived: Semaphore::new(0),
        release: Semaphore::new(0),
    });
    let limits = Limits {
        max_concurrent_per_tenant: 32,
        ..Limits::for_this_server()
    };
    let runtime = Runtime::start(limits, holding.clone(), Arc::new(Silent));
    let runtime = Arc::new(runtime.await.unwrap());
    runtime.prepare(generation(&greedy, &back)).await.unwrap();

    let mut calls = JoinSet::new();
    for name in names() {
        let runtime = Arc::clone(&runtime);
        let request = call("g", &name, "front", 1);
        calls.spawn(async move {
            let ended = runtime.invoke(request, budget(), CancellationToken::new());
            ended.await.map(|_| ())
        });
    }
    for _ in APPS_WITHIN_HALF_A_GIB..APPS {
        let refused = calls.join_next().await.unwrap().unwrap();
        assert_eq!(refused, Err(Error::Overloaded(Limit::Memory)));
    }
    let all_others = u32::try_from(APPS_WITHIN_HALF_A_GIB).unwrap();
    holding
        .arrived
        .acquire_many(all_others)
        .await
        .unwrap()
        .forget();
    holding.release.close();

    let served = calls.join_all().await;
    assert_eq!(served, vec![Ok(()); APPS_WITHIN_HALF_A_GIB]);
    assert_eq!(own.len(), OWN_BYTES_OF_THE_SERVER);
}
