use std::collections::BTreeMap;
use std::panic::AssertUnwindSafe;
use std::sync::{Arc, PoisonError};

use acloud_apps::DEFAULT_COMPONENT_SCOPE;
use acloud_core::servers::{Duty, JOBS_OF_A_SERVER, Part};
use acloud_platform::{Claim, Delivery, Fetches, MAX_REPORT_BYTES, Work};
use acloud_runtime::{
    Budget, Call, Caller, Identity, LeftOut, Limits, PluginId, Scope, TenantId, Val, Zone,
};
use futures_util::FutureExt;
use tokio_util::sync::CancellationToken;

use super::failure::Failure;
use super::flight::Flight;
use super::generations::Lease;
use super::running::Core;

const EVENT_HANDLER: &str = "acloud:platform/event-handler@1.0.0";
const JOB_HANDLER: &str = "acloud:platform/job-handler@1.0.0";
const WEBHOOK_HANDLER: &str = "acloud:platform/webhook-handler@1.0.0";
const SEARCH_SOURCE: &str = "acloud:platform/search-source@1.0.0";
const SOURCE_PAGE: u32 = 100;
const BACKGROUND_ZONE: &str = "internal";
const REPORT_VALUE_BYTES: usize = MAX_REPORT_BYTES + 64 * 1024;
const HANDLER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(25);

fn text(value: &str) -> Val {
    Val::String(value.to_owned())
}

fn record<const N: usize>(fields: [(&str, Val); N]) -> Val {
    Val::Record(fields.map(|(name, value)| (name.to_owned(), value)).into())
}

fn argument(delivery: &Delivery) -> (&'static str, &'static str, Vec<Val>) {
    let (interface, argument) = match &delivery.work {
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
        Work::Webhook { about, .. } => {
            let body = Val::List(Vec::new());
            let told = record([
                ("name", text(&delivery.name)),
                ("about", text(about)),
                ("body", body),
                ("attempt", Val::U32(delivery.attempt)),
            ]);
            (WEBHOOK_HANDLER, told)
        }
        Work::Source { after } => {
            let after = Val::Option(after.as_deref().map(|found| Box::new(text(found))));
            let args = vec![after, Val::U32(SOURCE_PAGE)];
            return (SEARCH_SOURCE, "entries", args);
        }
    };
    (interface, "handle", vec![argument])
}

fn outcome(results: &[Val]) -> Result<Option<Val>, String> {
    match results {
        [Val::Result(Ok(found))] => Ok(found.as_deref().cloned()),
        [Val::Result(Err(Some(reason)))] => match reason.as_ref() {
            Val::String(reason) => Err(reason.clone()),
            _ => Err("the handler failed".to_owned()),
        },
        _ => Err("the handler returned something else".to_owned()),
    }
}

pub(super) async fn contained<T>(work: impl Future<Output = T>) -> Result<T, String> {
    AssertUnwindSafe(work)
        .catch_unwind()
        .await
        .map_err(|_| "the work panicked".to_owned())
}

fn jobs(part: Part) -> i64 {
    i64::try_from(part.jobs()).unwrap_or(i64::MAX)
}

impl Core {
    fn follow_duty(&self) -> Arc<Duty> {
        let duty = self.services.servers.duty();
        let mut followed = self.followed.lock().unwrap_or_else(PoisonError::into_inner);
        if !Arc::ptr_eq(&followed, &duty) {
            let own = duty.own_apps().cloned().unwrap_or_default();
            let places = own.iter().map(|app| (app.clone(), duty.logins(app)));
            self.services.sql.give_places(places.collect());
            self.runtime.give_whole_server(&own);
            self.rest.wake();
            *followed = Arc::clone(&duty);
        }
        duty
    }

    async fn run_handler(&self, lease: &Lease, delivery: &Delivery) -> Result<Option<Val>, String> {
        let (interface, function, args) = argument(delivery);
        let call = Call {
            generation: lease.serving.id.clone(),
            plugin: PluginId::new(delivery.plugin.as_str()),
            interface: interface.to_owned(),
            function: function.to_owned(),
            args,
            caller: Caller {
                scope: Scope::new(delivery.scope.as_str()),
                tenant: TenantId::new(delivery.tenant.as_str()),
                zone: Zone::new(BACKGROUND_ZONE),
                identity: Identity::Service(delivery.plugin.as_str().into()),
                read_only: false,
                is_guest: false,
                address: None,
                by_hand: None,
                agent_key: delivery.agent_key,
                is_unattended: !matches!(delivery.work, Work::Webhook { .. }),
            },
            files: Vec::new(),
        };
        let value_bytes = match delivery.work {
            Work::Webhook { .. } => Some(REPORT_VALUE_BYTES),
            _ => None,
        };
        let budget = Budget {
            timeout: HANDLER_TIMEOUT,
            fuel: Limits::default().max_fuel,
            value_bytes,
        };
        let cancel = CancellationToken::new();
        let called = match &delivery.work {
            Work::Webhook { body, .. } => {
                let block = Some(body.clone());
                self.runtime
                    .invoke_carrying(call, block, budget, cancel, None)
                    .await
            }
            _ => self.runtime.invoke(call, budget, cancel).await,
        };
        let reply = called.map_err(|error| error.to_string())?;
        outcome(&reply.results)
    }

    async fn settle(&self, delivery: &Delivery, found: Option<Val>) -> Result<(), String> {
        if !matches!(delivery.work, Work::Source { .. }) {
            return Ok(());
        }
        let page = found.ok_or("the search source returned nothing")?;
        let (entries, next) =
            acloud_platform::entry_page(&page).map_err(|_| "the search source is malformed")?;
        self.services
            .capabilities
            .search
            .page(delivery, &entries, next.as_deref())
            .await
            .map_err(|error| error.to_string())
    }

    pub(super) async fn current_lease(&self) -> Result<Lease, Failure> {
        let active = self.active_number().await?;
        match self.leased(active) {
            Some(lease) => Ok(lease),
            None => self.synchronize().await,
        }
    }

    async fn attempt(&self, delivery: &Delivery) -> Result<Result<(), String>, Failure> {
        let lease = self.current_lease().await?;
        Ok(match self.run_handler(&lease, delivery).await {
            Ok(found) => self.settle(delivery, found).await,
            Err(reason) => Err(reason),
        })
    }

    async fn deliver(&self, delivery: &Delivery) -> Result<(), Failure> {
        let capabilities = &self.services.capabilities;
        let outcome = match contained(self.attempt(delivery)).await {
            Ok(attempted) => attempted?,
            Err(reason) => Err(reason),
        };
        match outcome {
            Ok(()) => capabilities.work.done(delivery).await?,
            Err(reason) => {
                tracing::warn!(
                    plugin = delivery.plugin,
                    name = delivery.name,
                    reason,
                    "work failed"
                );
                let now = capabilities.work.now().await?;
                capabilities.work.failed(delivery, &reason, now).await?;
            }
        }
        Ok(())
    }

    fn counted_against(
        &self,
        running: &BTreeMap<String, i64>,
        (duty, most): (&Duty, i64),
    ) -> BTreeMap<String, i64> {
        let serving = self.serving.read().unwrap_or_else(PoisonError::into_inner);
        let left_out = serving.iter().flat_map(|serving| &serving.left_out);
        let preparing = left_out.filter(|(_, why)| matches!(why, LeftOut::Preparing(_)));
        let mut counted = running.clone();
        for (app, part) in duty.placed() {
            *counted.entry(app.to_owned()).or_default() += most - jobs(part);
        }
        counted.extend(preparing.map(|(app, _)| (app.clone(), most)));
        counted
    }

    async fn claim_one(&self) -> Result<Option<Delivery>, Failure> {
        let mut running = self.running.lock().await;
        let total: i64 = running.values().sum();
        if usize::try_from(total).is_ok_and(|total| total >= JOBS_OF_A_SERVER)
            || self.retiring.is_closed()
        {
            return Ok(None);
        }
        let servers = &self.services.servers;
        let duty = servers.duty();
        let most = jobs(duty.of_other_apps());
        let counted = self.counted_against(&running, (&duty, most));
        let fetches = Fetches::of(&duty);
        let by = servers.name();
        let claim = Claim {
            by: &by,
            now: self.services.capabilities.work.now().await?,
            running: &counted,
            per_plugin: most,
            limit: 1,
            helped: fetches.helped(),
        };
        let found = self
            .services
            .capabilities
            .work
            .claim(DEFAULT_COMPONENT_SCOPE, claim)
            .await?
            .pop();
        if let Some(delivery) = &found {
            *running.entry(delivery.plugin.clone()).or_default() += 1;
        }
        Ok(found)
    }

    async fn release(&self, plugin: &str) {
        let mut running = self.running.lock().await;
        if let Some(count) = running.get_mut(plugin) {
            *count -= 1;
            if *count <= 0 {
                running.remove(plugin);
            }
        }
    }

    async fn deliver_contained(&self, delivery: &Delivery) {
        let failed = match contained(self.deliver(delivery)).await {
            Ok(Ok(())) => return,
            Ok(Err(error)) => error.to_string(),
            Err(reason) => reason,
        };
        tracing::error!(
            error = failed,
            plugin = delivery.plugin,
            "cannot deliver work"
        );
    }

    async fn work_slot(self: Arc<Self>, first: Delivery) {
        let mut next = Some(first);
        while let Some(delivery) = next {
            self.deliver_contained(&delivery).await;
            self.release(&delivery.plugin).await;
            next = self.claim_one().await.unwrap_or_else(|error| {
                tracing::error!(%error, "cannot claim work");
                self.rest.wake();
                None
            });
        }
    }
}

impl Flight {
    pub(super) async fn watch_reading(&self) {
        let host = &self.core.services.capabilities;
        match host.work.now().await {
            Ok(now) => {
                host.gifts.watch_reading(DEFAULT_COMPONENT_SCOPE, now).await;
            }
            Err(error) => tracing::warn!(%error, "cannot ask the database for the time"),
        }
    }

    pub(super) async fn deliver_work(&self) -> Result<(), Failure> {
        let host = &self.core.services.capabilities;
        let now = host.work.now().await?;
        let fetches = Fetches::of(&self.core.follow_duty());
        self.core
            .rest
            .turn(
                (&host.work, &host.gifts),
                (DEFAULT_COMPONENT_SCOPE, now, &fetches),
                self.look_for_work(now),
            )
            .await
    }

    async fn look_for_work(&self, now: i64) -> Result<(), Failure> {
        match self.lease().await {
            Ok(_) => {}
            Err(Failure::NoApps) => return Ok(()),
            Err(error) => return Err(error),
        }
        let core = &self.core;
        core.services
            .capabilities
            .prepare_work(DEFAULT_COMPONENT_SCOPE, now)
            .await?;
        while let Some(delivery) = core.claim_one().await? {
            let slot = core.clone().work_slot(delivery);
            core.around
                .spawn(Box::pin(core.retiring.track_future(slot)));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::contained;

    #[tokio::test]
    async fn a_panic_becomes_a_reason_and_the_caller_goes_on() {
        let failed: Result<(), String> = contained(async { panic!("lost") }).await;

        assert_eq!(failed, Err("the work panicked".to_owned()));
        assert_eq!(contained(async { 7 }).await, Ok(7));
    }
}
