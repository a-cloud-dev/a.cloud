use std::{sync::Arc, time::Duration};

use anyhow::{Context, Result, ensure};
use wash_runtime::{
    engine::Engine,
    host::{
        HostApi, HostBuilder,
        http::{DevRouter, Ingress},
    },
    types::{
        Component, LocalResources, Workload, WorkloadStartRequest, WorkloadState,
        WorkloadStopRequest,
    },
    wit::{Config, WitInterface},
};

fn component(name: &str, bytes: Vec<u8>) -> Component {
    Component {
        name: name.into(),
        bytes: bytes.into(),
        local_resources: LocalResources {
            memory_limit_mb: 64,
            cpu_limit: 1000,
            allowed_hosts: Default::default(),
            allowed_ip_name_lookups: Default::default(),
            allowed_host_loopback_ports: Default::default(),
            ..Default::default()
        },
        max_concurrency: 1,
        max_invocations: 100,
        pool_size: 1,
        ..Default::default()
    }
}

fn request(id: &str, components: Vec<Component>) -> WorkloadStartRequest {
    let mut config = Config::new();
    config.insert("host", "projects-canary");
    WorkloadStartRequest {
        workload_id: id.into(),
        workload: Workload {
            owner: None,
            plugin_secrets: Vec::new(),
            namespace: "acloud-experiment".into(),
            name: id.into(),
            annotations: Default::default(),
            service: None,
            components,
            host_interfaces: vec![WitInterface {
                namespace: "wasi".into(),
                package: "http".into(),
                interfaces: ["incoming-handler".into()].into_iter().collect(),
                config,
                ..Default::default()
            }],
            volumes: Vec::new(),
        },
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let provider = std::fs::read(args.next().context("missing provider .wasm path")?)?;
    let consumer = std::fs::read(args.next().context("missing consumer .wasm path")?)?;
    ensure!(args.next().is_none(), "expected exactly two fixture paths");
    let engine = Engine::builder().with_pooling_allocator(true).build()?;
    let ingress = Ingress::new(DevRouter::default(), "127.0.0.1:0".parse()?).await?;
    let addr = ingress.addr();
    let host = HostBuilder::new()
        .with_engine(engine)
        .with_http_handler(Arc::new(ingress))
        .build()?
        .start()
        .await?;

    let result = async {
        let missing = request(
            "missing-provider",
            vec![component("consumer", consumer.clone())],
        );
        let refused = host.workload_start(missing).await?.workload_status;
        ensure!(
            refused.workload_state == WorkloadState::Error,
            "a consumer unexpectedly started without its provider: {refused:?}"
        );
        println!("Missing provider refused: {}", refused.message);

        let id = "linked-projects";
        let linked = request(
            id,
            vec![
                component("provider", provider),
                component("consumer", consumer),
            ],
        );
        let started = host.workload_start(linked).await?.workload_status;
        ensure!(
            started.workload_state == WorkloadState::Running,
            "linked workload did not start: {started:?}"
        );

        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(5))
            .build()?;
        let title = client
            .get(format!("http://{addr}/7"))
            .header("Host", "projects-canary")
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        ensure!(title == "Projects provider canary", "wrong provider result");

        let status = client
            .get(format!("http://{addr}/8"))
            .header("Host", "projects-canary")
            .send()
            .await?
            .status();
        ensure!(
            status == reqwest::StatusCode::NOT_FOUND,
            "missing ID did not return 404"
        );

        host.workload_stop(WorkloadStopRequest {
            workload_id: id.into(),
        })
        .await?;
        println!("Projects WIT provider/consumer canary passed");
        Ok(())
    }
    .await;

    let shutdown = host.stop().await;
    result.and(shutdown)
}
