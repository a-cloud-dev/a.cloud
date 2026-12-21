use std::{
    collections::{HashMap, HashSet},
    io::{BufRead, Write},
    path::Path,
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, ensure};
use bytes::Bytes;
use http_body_util::{BodyExt, Empty};
use wash_runtime::{
    engine::{Engine, workload::ResolvedWorkload},
    host::{
        Host, HostApi, HostBuilder,
        http::{HostEgress, HostHandler, NullServer, handle_component_request},
    },
    observability::Meters,
    types::{
        Component, LocalResources, Workload, WorkloadStartRequest, WorkloadState,
        WorkloadStopRequest,
    },
    wit::WitInterface,
};
#[path = "../../../../server/src/services/component_runtime_shape.rs"]
mod shape;

type Target = (ResolvedWorkload, String);

#[derive(Default)]
struct InternalTrigger {
    null: NullServer,
    targets: Mutex<HashMap<String, Target>>,
}

#[async_trait::async_trait]
impl HostHandler for InternalTrigger {
    fn egress(&self) -> &dyn HostEgress {
        self.null.egress()
    }
    async fn start(&self) -> Result<()> {
        self.null.start().await
    }
    async fn stop(&self) -> Result<()> {
        self.null.stop().await
    }
    fn port(&self) -> u16 {
        self.null.port()
    }
    async fn on_workload_resolved(
        &self,
        workload: &ResolvedWorkload,
        component: &str,
    ) -> Result<()> {
        self.targets
            .lock()
            .map_err(|_| anyhow::anyhow!("target lock poisoned"))?
            .insert(workload.id().into(), (workload.clone(), component.into()));
        Ok(())
    }
    async fn on_workload_unbind(&self, id: &str) -> Result<()> {
        self.targets
            .lock()
            .map_err(|_| anyhow::anyhow!("target lock poisoned"))?
            .remove(id);
        Ok(())
    }
}

// These are operator rights held exclusively by this in-process fixture driver.
// Package metadata can request a particular tuple but cannot grant that tuple.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct Edge {
    provider: String,
    consumer: String,
    interface: String,
}

struct Package {
    edge: Edge,
    provider: Vec<u8>,
    consumer: Vec<u8>,
}

fn artifact(path: &Path) -> Result<Vec<u8>> {
    ensure!(
        path.metadata()?.len() <= 8 * 1024 * 1024,
        "fixture artifact too large"
    );
    Ok(std::fs::read(path)?)
}

impl Package {
    fn read(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)?;
        let fields: Vec<_> = text.trim().split('\t').collect();
        let [provider, consumer, interface, provider_file, consumer_file] = fields.as_slice()
        else {
            anyhow::bail!("expected one five-column package manifest");
        };
        ensure!(
            provider != consumer && !provider.is_empty() && !consumer.is_empty(),
            "invalid component names"
        );
        ensure!(
            interface.contains(':')
                && interface.contains('/')
                && interface.contains('@')
                && !interface.starts_with("wasi:"),
            "expected an exact non-WASI interface ID"
        );
        let parent = path.parent().context("manifest needs artifact directory")?;
        Ok(Self {
            edge: Edge {
                provider: (*provider).into(),
                consumer: (*consumer).into(),
                interface: (*interface).into(),
            },
            provider: artifact(&parent.join(provider_file))?,
            consumer: artifact(&parent.join(consumer_file))?,
        })
    }

    fn verify(&self, engine: &Engine) -> Result<()> {
        let engine = engine.inner();
        let provider = wasmtime::component::Component::new(engine, &self.provider)?;
        let consumer = wasmtime::component::Component::new(engine, &self.consumer)?;
        shape::verify_shape(engine, &provider, &consumer, &self.edge.interface)
    }
}

fn component(name: String, bytes: Vec<u8>) -> Component {
    Component {
        name,
        bytes: bytes.into(),
        local_resources: LocalResources {
            memory_limit_mb: 64,
            ..Default::default()
        },
        max_concurrency: 1,
        max_invocations: 25,
        pool_size: 0,
        ..Default::default()
    }
}

async fn start(host: &Host, engine: &Engine, id: &str, package: Package) -> Result<()> {
    package.verify(engine)?;
    let started = host
        .workload_start(WorkloadStartRequest {
            workload_id: id.into(),
            workload: Workload {
                namespace: "frozen-fixture".into(),
                name: id.into(),
                owner: None,
                annotations: Default::default(),
                service: None,
                plugin_secrets: vec![],
                volumes: vec![],
                host_interfaces: vec![WitInterface::from("wasi:http/incoming-handler")],
                components: vec![
                    component(package.edge.provider, package.provider),
                    component(package.edge.consumer, package.consumer),
                ],
            },
        })
        .await?
        .workload_status;
    ensure!(
        started.workload_state == WorkloadState::Running,
        "typed workload refused: {}",
        started.message
    );
    Ok(())
}

async fn invoke(trigger: &InternalTrigger, id: &str, path: &str) -> Result<String> {
    let (workload, component) = trigger
        .targets
        .lock()
        .map_err(|_| anyhow::anyhow!("target lock poisoned"))?
        .get(id)
        .cloned()
        .context("entrypoint not bound")?;
    let pre = workload
        .components()
        .read()
        .await
        .get(component.as_str())
        .context("entrypoint disappeared")?
        .pre_instantiate_ref()?;
    let identity = workload.component_identity(&component).await;
    let store = workload.new_store(&component).await?;
    let req = http::Request::builder()
        .uri(format!("http://internal.invalid{path}"))
        .body(
            Empty::<Bytes>::new()
                .map_err(|never| match never {})
                .boxed_unsync(),
        )?;
    let response =
        handle_component_request(store, pre, req, Meters::default().guest(), &identity).await?;
    let status = response.status();
    let bytes = response.into_body().collect().await?.to_bytes();
    Ok(format!(
        "{} {}",
        status.as_u16(),
        std::str::from_utf8(&bytes)?
    ))
}

#[tokio::main]
async fn main() -> Result<()> {
    let trigger = Arc::new(InternalTrigger::default());
    let engine = Engine::builder().build()?;
    let host = HostBuilder::new()
        .with_engine(engine.clone())
        .with_http_handler(trigger.clone())
        .build()?
        .start()
        .await?;
    let mut grants = HashSet::new();
    let mut enabled = HashMap::<String, Edge>::new();
    println!("READY {}", std::process::id());
    std::io::stdout().flush()?;
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let command: Vec<_> = line.split('\t').collect();
        let result = async {
            match command.as_slice() {
                ["grant" | "revoke", provider, consumer, interface] => {
                    let edge = Edge {
                        provider: (*provider).into(),
                        consumer: (*consumer).into(),
                        interface: (*interface).into(),
                    };
                    if command[0] == "grant" {
                        grants.insert(edge);
                    } else {
                        grants.remove(&edge);
                    }
                    Ok("OK".into())
                }
                ["load", id, manifest] => {
                    ensure!(!enabled.contains_key(*id), "workload already enabled");
                    let package = Package::read(Path::new(manifest))?;
                    ensure!(grants.contains(&package.edge), "capability not approved");
                    let edge = package.edge.clone();
                    start(&host, &engine, id, package).await?;
                    enabled.insert((*id).into(), edge);
                    Ok("OK".into())
                }
                ["call", id, path] => {
                    let edge = enabled.get(*id).context("workload disabled")?;
                    ensure!(grants.contains(edge), "capability not approved at dispatch");
                    invoke(&trigger, id, path).await
                }
                ["disable", id] => {
                    ensure!(enabled.remove(*id).is_some(), "workload disabled");
                    host.workload_stop(WorkloadStopRequest {
                        workload_id: (*id).into(),
                    })
                    .await?;
                    ensure!(
                        !trigger
                            .targets
                            .lock()
                            .map_err(|_| anyhow::anyhow!("target lock poisoned"))?
                            .contains_key(*id),
                        "disabled target remained registered"
                    );
                    Ok("OK".into())
                }
                _ => anyhow::bail!("unknown fixture command"),
            }
        }
        .await;
        match result {
            Ok(output) => println!("{output}"),
            Err(error) => println!(
                "DENIED {}",
                error.to_string().lines().next().unwrap_or("error")
            ),
        }
        std::io::stdout().flush()?;
    }
    host.stop().await
}
