use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use acloud_core::{
    Cloud,
    plugins::{ComponentFailure, DEFAULT_COMPONENT_SCOPE, record_failure},
};
use acloud_runtime::{AuditSink, Caller, EntryRecord, Error, HopRecord};
use tokio::{sync::mpsc, task::JoinHandle};

use super::authority::user_id;

const QUEUED_RECORDS: usize = 1024;
const MAX_REASON_CHARS: usize = 300;

pub(super) struct AuditQueue {
    queue: mpsc::Sender<ComponentFailure>,
    dropped: AtomicU64,
}

impl AuditQueue {
    pub(super) fn start(cloud: Cloud) -> (Arc<Self>, JoinHandle<()>) {
        let (queue, mut records) = mpsc::channel::<ComponentFailure>(QUEUED_RECORDS);
        let writer = tokio::spawn(async move {
            while let Some(record) = records.recv().await {
                if let Err(error) = keep(&cloud, &record).await {
                    tracing::error!(%error, plugin = %record.plugin, "cannot audit a component failure");
                }
            }
        });
        let sink = Arc::new(Self {
            queue,
            dropped: AtomicU64::new(0),
        });
        (sink, writer)
    }

    pub(super) fn failed(&self, caller: &Caller, plugin: &str, target: &str, error: &Error) {
        let record = ComponentFailure {
            actor: user_id(caller),
            plugin: plugin.to_owned(),
            denied: matches!(error, Error::Denied(_)),
            reason: format!("{target}: {error}")
                .chars()
                .take(MAX_REASON_CHARS)
                .collect(),
        };
        if self.queue.try_send(record).is_err() {
            let dropped = self.dropped.fetch_add(1, Ordering::Relaxed) + 1;
            tracing::error!(dropped, plugin, "a component audit record was dropped");
        }
    }

    pub(super) fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

async fn keep(cloud: &Cloud, record: &ComponentFailure) -> Result<(), acloud_base::Error> {
    let mut c = cloud.connection().await?;
    record_failure(&mut c, DEFAULT_COMPONENT_SCOPE, record).await
}

impl AuditSink for AuditQueue {
    fn record_entry(&self, entry: EntryRecord) {
        let request = &entry.request;
        if let Err(error) = &entry.outcome {
            let target = format!("{}#{}", request.interface, request.function);
            self.failed(&request.caller, request.plugin.as_str(), &target, error);
        }
    }

    fn record(&self, hop: HopRecord) {
        let request = &hop.request;
        if let Err(error) = &hop.outcome {
            let provider = hop
                .provider
                .as_ref()
                .map(|found| format!(" of {}", found.plugin))
                .unwrap_or_default();
            let target = format!("{}#{}{provider}", request.interface, request.function);
            self.failed(&request.caller, request.consumer.as_str(), &target, error);
        }
    }
}
