use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use acloud_core::Cloud;
use acloud_core::mail::{QueueItem, parse_address};
use futures_util::TryStreamExt;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use super::Outcome;
use super::config::DeliveryConfig;
use super::config::Relay;
use super::policy::{self, Mode};
use super::route::{self, Target};
use super::send::{self, Delivery};
use crate::smtp::Shutdown;

#[derive(Clone)]
pub struct Worker {
    pub(super) cloud: Cloud,
    pub(super) config: Arc<DeliveryConfig>,
    shutdown: Shutdown,
    global: Arc<Semaphore>,
    domains: Arc<Mutex<HashMap<String, Arc<Semaphore>>>>,
}

impl Worker {
    pub fn new(cloud: Cloud, config: Arc<DeliveryConfig>, shutdown: Shutdown) -> Self {
        Self {
            global: Arc::new(Semaphore::new(config.max_concurrent.max(1))),
            domains: Arc::default(),
            cloud,
            config,
            shutdown,
        }
    }

    pub fn config(&self) -> Arc<DeliveryConfig> {
        Arc::clone(&self.config)
    }

    pub async fn run(&self) {
        let mut shutdown = self.shutdown.clone();
        while !shutdown.is_requested() {
            let handled = self.run_once().await;
            if handled == 0 {
                tokio::select! {
                    () = shutdown.wait() => {}
                    () = tokio::time::sleep(self.config.poll_interval) => {}
                }
            }
        }
    }

    pub async fn run_once(&self) -> usize {
        self.purge_old_keys().await;
        let items = match self.cloud.mail.claim_due(self.config.batch).await {
            Ok(items) => items,
            Err(error) => {
                tracing::warn!(%error, "the outbound queue could not be read");
                return 0;
            }
        };
        let handled = items.len();
        self.deliver_all(items).await;
        self.send_notices().await;
        handled
    }

    async fn purge_old_keys(&self) {
        if let Err(error) = self.cloud.mail.purge_retired_dkim().await {
            tracing::warn!(%error, "old DKIM keys could not be removed");
        }
    }

    async fn deliver_all(&self, items: Vec<QueueItem>) {
        let mut running = JoinSet::new();
        for item in items {
            let worker = self.clone();
            running.spawn(async move { worker.deliver_item(item).await });
        }
        while running.join_next().await.is_some() {}
    }

    pub(super) async fn read_blob(&self, hash: &str) -> Option<Vec<u8>> {
        let stream = self
            .cloud
            .files
            .blobs()
            .read(hash, 0, u64::MAX)
            .await
            .ok()?;
        let chunks: Vec<bytes::Bytes> = stream.try_collect().await.ok()?;
        Some(chunks.concat())
    }

    async fn deliver_item(&self, item: QueueItem) {
        let Some(raw) = self.read_blob(&item.blob).await else {
            tracing::warn!(
                queue_id = item.id,
                "the message of a queue item could not be read"
            );
            return;
        };
        let raw = self.signed(raw).await;
        let mut by_domain: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for recipient in &item.recipients {
            match parse_address(&recipient.address) {
                Ok(parsed) => by_domain
                    .entry(parsed.domain)
                    .or_default()
                    .push(recipient.address.clone()),
                Err(_) => {
                    self.record(
                        item.id,
                        &recipient.address,
                        &Outcome::Permanent("the address is not valid".to_owned()),
                    )
                    .await;
                }
            }
        }
        for (domain, recipients) in by_domain {
            let results = self
                .deliver_domain(&item.envelope_from, &domain, &recipients, &raw)
                .await;
            for (address, outcome) in recipients.iter().zip(results) {
                self.record(item.id, address, &outcome).await;
            }
        }
    }

    async fn relay(&self) -> Option<Relay> {
        match self.cloud.mail.relay_settings().await {
            Ok(Some(stored)) => Some(Relay::from_settings(&stored, self.config.keys.as_ref())),
            Ok(None) => self.config.relay.clone(),
            Err(error) => {
                tracing::warn!(%error, "the relay settings could not be read; the configured relay is used");
                self.config.relay.clone()
            }
        }
    }

    async fn routes(
        &self,
        domain: &str,
        relay: Option<&Relay>,
    ) -> Result<(Vec<Target>, bool), Outcome> {
        if let Some(relay) = relay {
            return Ok((vec![super::relay::target(relay).await?], true));
        }
        let targets = route::targets(&self.config, domain).await?;
        let policy = if self.config.mta_sts {
            super::sts::policy_for(&self.cloud, &self.config, domain).await
        } else {
            None
        };
        let Some(policy) = policy.filter(|p| p.mode == Mode::Enforce) else {
            return Ok((targets, false));
        };
        let allowed: Vec<Target> = targets
            .into_iter()
            .filter(|target| policy::mx_allowed(&policy.mx, &target.host))
            .collect();
        if allowed.is_empty() {
            return Err(Outcome::Temporary(
                "no mail exchanger of the domain is allowed by its MTA-STS policy".to_owned(),
            ));
        }
        Ok((allowed, true))
    }

    async fn deliver_domain(
        &self,
        sender: &str,
        domain: &str,
        recipients: &[String],
        raw: &[u8],
    ) -> Vec<Outcome> {
        let all = |outcome: Outcome| recipients.iter().map(|_| outcome.clone()).collect();
        if self.backing_off(domain).await {
            return all(Outcome::Temporary(
                "the destination is backing off after repeated failures".to_owned(),
            ));
        }
        let relay = self.relay().await;
        let (targets, enforce) = match self.routes(domain, relay.as_ref()).await {
            Ok(found) => found,
            Err(outcome) => return all(outcome),
        };
        let lane = self.lane(domain);
        let _domain_slot = lane.acquire().await;
        let _global_slot = self.global.acquire().await;
        let delivery = Delivery {
            sender,
            recipients,
            message: raw,
        };
        match self
            .try_hosts(targets, &delivery, enforce, relay.as_ref())
            .await
        {
            Ok(outcomes) => {
                self.note_destination(domain, &outcomes).await;
                outcomes
            }
            Err(last) => {
                self.count_failure(domain).await;
                all(last)
            }
        }
    }

    async fn backing_off(&self, domain: &str) -> bool {
        self.cloud.mail.destination_wait(domain).await.unwrap_or(0) > 0
    }

    async fn count_failure(&self, domain: &str) {
        if let Err(error) = self.cloud.mail.destination_failed(domain).await {
            tracing::warn!(%error, domain, "a destination failure could not be counted");
        }
    }

    async fn try_hosts(
        &self,
        targets: Vec<Target>,
        delivery: &Delivery<'_>,
        enforce: bool,
        relay: Option<&Relay>,
    ) -> Result<Vec<Outcome>, Outcome> {
        let mut last = Outcome::Unreachable("no mail exchanger could be reached".to_owned());
        for Target { host, addresses } in targets {
            for address in addresses {
                let attempt = match relay {
                    Some(relay) => {
                        super::relay::attempt(&self.config, relay, address, delivery).await
                    }
                    None => send::attempt(&self.config, &host, address, delivery, enforce).await,
                };
                match attempt {
                    Ok(outcomes) => return Ok(outcomes),
                    Err(outcome) => last = outcome.after(last),
                }
            }
        }
        Err(last)
    }

    async fn note_destination(&self, domain: &str, outcomes: &[Outcome]) {
        if outcomes
            .iter()
            .any(|outcome| matches!(outcome, Outcome::Delivered))
            && let Err(error) = self.cloud.mail.destination_ok(domain).await
        {
            tracing::warn!(%error, domain, "a destination could not be marked healthy");
        }
    }

    async fn signed(&self, raw: Vec<u8>) -> Vec<u8> {
        let Some(keys) = &self.config.keys else {
            return raw;
        };
        if crate::smtp::headers::count(&raw, "dkim-signature") > 0 {
            return raw;
        }
        let domain = mail_auth::AuthenticatedMessage::parse(&raw).and_then(|message| {
            message
                .first_from_address()
                .rsplit_once('@')
                .map(|(_, domain)| domain.to_owned())
        });
        let Some(domain) = domain else {
            return raw;
        };
        match super::dkim::sign(&self.cloud, keys, &domain, &raw).await {
            super::dkim::Signing::Signed(signed) => signed,
            super::dkim::Signing::NoKey => raw,
            super::dkim::Signing::Failed(reason) => {
                tracing::warn!(%reason, domain, "queued mail goes out unsigned");
                raw
            }
        }
    }

    fn lane(&self, domain: &str) -> Arc<Semaphore> {
        let mut lanes = self.domains.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(
            lanes
                .entry(domain.to_owned())
                .or_insert_with(|| Arc::new(Semaphore::new(self.config.per_domain.max(1)))),
        )
    }

    async fn record(&self, queue_id: i64, address: &str, outcome: &Outcome) {
        let mail = &self.cloud.mail;
        let result = match outcome {
            Outcome::Delivered => mail.mark_delivered(queue_id, address).await,
            Outcome::Unreachable(reason) | Outcome::Temporary(reason) => {
                mail.mark_temp_failure(queue_id, address, reason).await
            }
            Outcome::Permanent(reason) => {
                mail.mark_permanent_failure(queue_id, address, reason).await
            }
        };
        if let Err(error) = result {
            tracing::warn!(%error, queue_id, "a delivery result could not be recorded");
        }
    }
}
