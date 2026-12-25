mod model;
mod policy;
mod refused;

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use sqlx::{FromRow, PgConnection, PgPool};

use crate::error::{Error, Result};
use crate::events::{CHANNEL_ACCESS_CHANGED, EventBus};
use crate::plugins::commit_rights;
use crate::secret::unix_now;

pub use model::{
    AccessDecision, ExposurePolicy, NetworkZone, OutsideUi, SUITE_APPS, TargetKind, TrustContext,
    ZoneSnapshot,
};
pub use policy::{
    allowed_search_kinds, app_for_search_kind, decide, parse_cidr, plugin_id_from_path,
    resolve_trust,
};

const CACHE_TTL: Duration = Duration::from_secs(5);

#[derive(FromRow)]
struct ZoneRow {
    id: String,
    label: String,
    rank: i32,
    cidrs: Vec<String>,
    proxy_header_value: String,
}

#[derive(FromRow)]
struct PolicyRow {
    target_kind: String,
    target_id: String,
    min_zone_id: String,
    outside_ui: String,
    mask_metadata: bool,
    allow_cross_zone_write_only: bool,
}

struct Cached {
    at: Instant,
    snapshot: Arc<ZoneSnapshot>,
}

#[derive(Clone)]
pub struct Access {
    db: PgPool,
    events: EventBus,
    cache: Arc<RwLock<Option<Cached>>>,
}

impl Access {
    pub(crate) fn new(db: PgPool, events: EventBus) -> Self {
        Self {
            db,
            events,
            cache: Arc::new(RwLock::new(None)),
        }
    }

    pub async fn snapshot(&self) -> Result<Arc<ZoneSnapshot>> {
        if let Ok(guard) = self.cache.read()
            && let Some(cached) = guard.as_ref()
            && cached.at.elapsed() < CACHE_TTL
        {
            return Ok(Arc::clone(&cached.snapshot));
        }
        let fresh = Arc::new(self.load_snapshot().await?);
        if let Ok(mut guard) = self.cache.write() {
            *guard = Some(Cached {
                at: Instant::now(),
                snapshot: Arc::clone(&fresh),
            });
        }
        Ok(fresh)
    }

    pub async fn current(&self) -> Result<ZoneSnapshot> {
        self.load_snapshot().await
    }

    pub fn invalidate(&self) {
        if let Ok(mut guard) = self.cache.write() {
            *guard = None;
        }
    }

    pub fn spawn_invalidation_listener(&self) {
        let access = self.clone();
        let events = self.events.clone();
        tokio::spawn(async move {
            let Ok(mut rx) = events.subscribe(CHANNEL_ACCESS_CHANGED).await else {
                return;
            };
            while let Some(event) = rx.recv().await {
                if event.origin != events.origin() {
                    access.invalidate();
                }
            }
        });
    }

    pub async fn save_zones(&self, zones: &[NetworkZone]) -> Result<Arc<ZoneSnapshot>> {
        validate_zones(zones)?;
        let now = unix_now();
        let mut tx = self.db.begin().await?;
        for zone in zones {
            sqlx::query(
                "INSERT INTO network_zones (id, label, rank, cidrs, proxy_header_value, created_at) \
                 VALUES ($1, $2, $3, $4, $5, $6) \
                 ON CONFLICT (id) DO UPDATE SET \
                     label = excluded.label, \
                     rank = excluded.rank, \
                     cidrs = excluded.cidrs, \
                     proxy_header_value = excluded.proxy_header_value",
            )
            .bind(&zone.id)
            .bind(zone.label.trim())
            .bind(zone.rank)
            .bind(&zone.cidrs)
            .bind(zone.proxy_header_value.trim())
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        commit_rights(tx).await?;
        self.invalidate();
        let _ = self.events.publish(CHANNEL_ACCESS_CHANGED, "zones").await;
        self.snapshot().await
    }

    pub async fn save_policies(&self, policies: &[ExposurePolicy]) -> Result<Arc<ZoneSnapshot>> {
        validate_policies(policies)?;
        let mut tx = self.db.begin().await?;
        sqlx::query("DELETE FROM exposure_policies")
            .execute(&mut *tx)
            .await?;
        for policy in policies {
            sqlx::query(
                "INSERT INTO exposure_policies \
                 (target_kind, target_id, min_zone_id, outside_ui, mask_metadata, allow_cross_zone_write_only) \
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(policy.target_kind.as_str())
            .bind(&policy.target_id)
            .bind(&policy.min_zone_id)
            .bind(policy.outside_ui.as_str())
            .bind(policy.mask_metadata)
            .bind(policy.allow_cross_zone_write_only)
            .execute(&mut *tx)
            .await?;
        }
        commit_rights(tx).await?;
        self.invalidate();
        let _ = self
            .events
            .publish(CHANNEL_ACCESS_CHANGED, "policies")
            .await;
        self.snapshot().await
    }

    async fn load_snapshot(&self) -> Result<ZoneSnapshot> {
        let mut connection = self.db.acquire().await?;
        load_zones(&mut connection).await
    }
}

pub(crate) async fn load_zones(connection: &mut PgConnection) -> Result<ZoneSnapshot> {
    let zone_rows = sqlx::query_as::<_, ZoneRow>(
        "SELECT id, label, rank, cidrs, proxy_header_value \
         FROM network_zones ORDER BY rank ASC, id ASC",
    )
    .fetch_all(&mut *connection)
    .await?;
    let policy_rows = sqlx::query_as::<_, PolicyRow>(
        "SELECT target_kind, target_id, min_zone_id, outside_ui, \
                mask_metadata, allow_cross_zone_write_only \
         FROM exposure_policies ORDER BY target_kind ASC, target_id ASC",
    )
    .fetch_all(&mut *connection)
    .await?;
    let zones = zone_rows
        .into_iter()
        .map(|row| NetworkZone {
            id: row.id,
            label: row.label,
            rank: row.rank,
            cidrs: row.cidrs,
            proxy_header_value: row.proxy_header_value,
        })
        .collect();
    let mut policies = BTreeMap::new();
    for row in policy_rows {
        if let (Some(target_kind), Some(outside_ui)) = (
            TargetKind::parse(&row.target_kind),
            OutsideUi::parse(&row.outside_ui),
        ) {
            policies.insert(
                (target_kind, row.target_id.clone()),
                ExposurePolicy {
                    target_kind,
                    target_id: row.target_id,
                    min_zone_id: row.min_zone_id,
                    outside_ui,
                    mask_metadata: row.mask_metadata,
                    allow_cross_zone_write_only: row.allow_cross_zone_write_only,
                },
            );
        }
    }
    Ok(ZoneSnapshot {
        zones,
        policies,
        refused: refused::load(connection).await?,
    })
}

fn validate_zones(zones: &[NetworkZone]) -> Result<()> {
    if zones.is_empty() || zones.len() > 16 {
        return Err(Error::invalid(
            "zones",
            "must provide between 1 and 16 zones",
        ));
    }
    for zone in zones {
        if !valid_id(&zone.id) {
            return Err(Error::invalid("zones", "invalid zone id"));
        }
        if zone.label.trim().is_empty() || zone.label.len() > 64 {
            return Err(Error::invalid("zones", "invalid zone label"));
        }
        for cidr in &zone.cidrs {
            if parse_cidr(cidr).is_none() {
                return Err(Error::invalid(
                    "zones",
                    format!("invalid CIDR or IP address: {cidr}"),
                ));
            }
        }
    }
    Ok(())
}

fn validate_policies(policies: &[ExposurePolicy]) -> Result<()> {
    if policies.len() > 256 {
        return Err(Error::invalid("policies", "too many exposure policies"));
    }
    for policy in policies {
        if !valid_id(&policy.target_id) || !valid_id(&policy.min_zone_id) {
            return Err(Error::invalid("policies", "invalid policy identifier"));
        }
    }
    Ok(())
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
        })
}
