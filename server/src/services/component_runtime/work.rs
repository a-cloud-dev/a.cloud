use std::time::{SystemTime, UNIX_EPOCH};

use acloud_core::capabilities::{Delivery, Work};
use acloud_core::plugins::DEFAULT_COMPONENT_SCOPE;
use acloud_runtime::{Budget, Call, Caller, Identity, PluginId, Scope, TenantId, Val, Zone};
use tokio_util::sync::CancellationToken;

use super::engine::Engine;
use super::failure::RuntimeFailure;
use super::flight::Flight;
use super::generations::Lease;

const EVENT_HANDLER: &str = "acloud:platform/event-handler@1.0.0";
const JOB_HANDLER: &str = "acloud:platform/job-handler@1.0.0";
const BACKGROUND_ZONE: &str = "internal";
const PER_ROUND: i64 = 16;
const HANDLER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(25);

fn now_micros() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_micros()).ok())
        .unwrap_or_default()
}

fn text(value: &str) -> Val {
    Val::String(value.to_owned())
}

fn record<const N: usize>(fields: [(&str, Val); N]) -> Val {
    Val::Record(fields.map(|(name, value)| (name.to_owned(), value)).into())
}

fn argument(delivery: &Delivery) -> (&'static str, Val) {
    match &delivery.work {
        Work::Event {
            id,
            source,
            subject_kind,
            subject_id,
            at,
        } => {
            let subject = record([("kind", text(subject_kind)), ("id", text(subject_id))]);
            let event = record([
                ("id", text(id)),
                ("source", text(source)),
                ("name", text(&delivery.name)),
                ("subject", subject),
                ("at", Val::S64(*at)),
            ]);
            (EVENT_HANDLER, event)
        }
        Work::Job { input } => {
            let run = record([
                ("name", text(&delivery.name)),
                ("input", text(input)),
                ("attempt", Val::U32(delivery.attempt)),
            ]);
            (JOB_HANDLER, run)
        }
    }
}

fn outcome(results: &[Val]) -> Result<(), String> {
    match results {
        [Val::Result(Ok(_))] => Ok(()),
        [Val::Result(Err(Some(reason)))] => match reason.as_ref() {
            Val::String(reason) => Err(reason.clone()),
            _ => Err("the handler failed".to_owned()),
        },
        _ => Err("the handler returned something else".to_owned()),
    }
}

impl Engine {
    async fn run_handler(&self, lease: &Lease, delivery: &Delivery) -> Result<(), String> {
        let (interface, argument) = argument(delivery);
        let call = Call {
            generation: lease.serving.id.clone(),
            plugin: PluginId::new(delivery.plugin.as_str()),
            interface: interface.to_owned(),
            function: "handle".to_owned(),
            args: vec![argument],
            caller: Caller {
                scope: Scope::new(delivery.scope.as_str()),
                tenant: TenantId::new(delivery.tenant.as_str()),
                zone: Zone::new(BACKGROUND_ZONE),
                identity: Identity::Service(delivery.plugin.as_str().into()),
            },
        };
        let budget = Budget {
            timeout: HANDLER_TIMEOUT,
            fuel: super::engine::limits().max_fuel,
        };
        let reply = self
            .runtime
            .invoke(call, budget, CancellationToken::new())
            .await
            .map_err(|error| error.to_string())?;
        outcome(&reply.results)
    }

    async fn deliver(&self, lease: &Lease, delivery: Delivery) -> Result<(), RuntimeFailure> {
        let capabilities = &self.services.capabilities;
        match self.run_handler(lease, &delivery).await {
            Ok(()) => capabilities.work_done(&delivery).await?,
            Err(reason) => {
                tracing::warn!(
                    plugin = delivery.plugin,
                    name = delivery.name,
                    reason,
                    "work failed"
                );
                capabilities
                    .work_failed(&delivery, &reason, now_micros())
                    .await?;
            }
        }
        Ok(())
    }
}

impl Flight {
    pub(crate) async fn deliver_work(&self) -> Result<usize, RuntimeFailure> {
        let lease = self.lease().await?;
        let capabilities = &self.engine.services.capabilities;
        let scope = DEFAULT_COMPONENT_SCOPE;
        capabilities.prepare_work(scope, now_micros()).await?;
        let switched_off = self.engine.cloud.instance.read().await?.disabled_apps;
        let due = capabilities
            .claim_work(scope, now_micros(), &switched_off, PER_ROUND)
            .await?;
        let count = due.len();
        let runs = due
            .into_iter()
            .map(|delivery| self.engine.deliver(&lease, delivery));
        futures_util::future::join_all(runs)
            .await
            .into_iter()
            .collect::<Result<(), _>>()?;
        Ok(count)
    }
}
