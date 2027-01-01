use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{
    Arc, Mutex, PoisonError,
    atomic::{AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_base::audit::{Event, Outcome, note, text_details};
use acloud_core::Cloud;
use acloud_runtime::{AuditSink, Caller, EntryRecord, Error, HopRecord};
use serde_json::json;
use tokio::{sync::mpsc, task::JoinHandle};

use super::authority::user_id;

const QUEUED_RECORDS: usize = 1024;
const MAX_REASON_CHARS: usize = 300;
const NOT_SIGNED_IN: &str = "nobody is signed in on this connection";
const VISITORS_IN_A_WINDOW: usize = 1000;
const VISITOR_WINDOW: Duration = Duration::from_secs(3600);

#[derive(Default)]
struct Visitors(Mutex<HashMap<(String, IpAddr), Instant>>);

impl Visitors {
    fn is_known(&self, plugin: &str, address: IpAddr) -> bool {
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        seen.retain(|_, at| at.elapsed() < VISITOR_WINDOW);
        let visitor = (plugin.to_owned(), address);
        if seen.contains_key(&visitor) || seen.len() >= VISITORS_IN_A_WINDOW {
            return true;
        }
        seen.insert(visitor, Instant::now());
        false
    }
}

fn shortened(reason: &str) -> String {
    reason.chars().take(MAX_REASON_CHARS).collect()
}

struct ComponentFailure {
    actor: Option<i64>,
    is_visitor: bool,
    address: Option<IpAddr>,
    plugin: String,
    denied: bool,
    reason: String,
}

pub(super) struct AuditQueue {
    queue: mpsc::Sender<ComponentFailure>,
    dropped: AtomicU64,
    visitors: Visitors,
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
            visitors: Visitors::default(),
        });
        (sink, writer)
    }

    pub(super) fn failed(&self, caller: &Caller, plugin: &str, target: &str, error: &Error) {
        self.push(ComponentFailure {
            actor: user_id(caller),
            is_visitor: caller.is_guest,
            address: caller.address,
            plugin: plugin.to_owned(),
            denied: matches!(error, Error::Denied(_)),
            reason: shortened(&format!("{target}: {error}")),
        });
    }

    pub(super) fn turned_away(&self, address: IpAddr, plugin: &str, step: &str) {
        if self.visitors.is_known(plugin, address) {
            return;
        }
        self.push(ComponentFailure {
            actor: None,
            is_visitor: true,
            address: Some(address),
            plugin: plugin.to_owned(),
            denied: true,
            reason: shortened(&format!("{step}: {NOT_SIGNED_IN}")),
        });
    }

    fn push(&self, record: ComponentFailure) {
        let plugin = record.plugin.clone();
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
    let action = if record.denied {
        "component.deny"
    } else {
        "component.fail"
    };
    let details = json!({"scope": DEFAULT_COMPONENT_SCOPE, "reason": record.reason});
    let address = record
        .address
        .map_or_else(String::new, |address| address.to_string());
    let event = Event::new(record.actor, action, Outcome::Fail)
        .about("component", &record.plugin, &record.plugin)
        .with(text_details(details))
        .sent_from(&address, "");
    let event = if record.is_visitor {
        event.by_a_visitor()
    } else {
        event
    };
    note(&cloud.base, event).await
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_visitor_is_told_once_in_a_while_and_only_so_many_are_told() {
        let visitors = Visitors::default();
        let address = |last: u16| IpAddr::from([0x2001, 0xdb8, 0, 0, 0, 0, 0, last]);

        assert!(!visitors.is_known("mail", address(0)));
        assert!(visitors.is_known("mail", address(0)));
        assert!(!visitors.is_known("chat", address(0)));
        let told = (1..2000).filter(|last| !visitors.is_known("mail", address(*last)));
        assert_eq!(told.count(), VISITORS_IN_A_WINDOW - 2);
    }
}
