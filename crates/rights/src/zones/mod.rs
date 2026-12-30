mod model;
mod origin;
mod policy;
mod refused;
mod saving;

use std::collections::BTreeMap;
use std::sync::Arc;

use sqlx::{FromRow, PgConnection};

use acloud_base::rights::{Kept, Proof};
use acloud_base::secret::unix_now;
use acloud_base::{Db, Error, Result, set_settings};
use acloud_people::By;

pub use model::{
    AccessDecision, ExposurePolicy, NetworkZone, OutsideUi, SUITE_APPS, TargetKind, TrustContext,
    ZoneSnapshot,
};
pub use origin::Origin;
pub use policy::{decide, files_decision, parse_cidr, resolve_trust, trust_in_zone};
pub use saving::{SaveRefusal, refusal_to_save};

#[derive(Clone, Copy, Debug)]
pub struct FilesClosed;

#[derive(Clone, Debug)]
pub struct ClientAddress(pub String);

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

#[derive(Clone)]
pub struct Access {
    db: Db,
    kept: Kept<ZoneSnapshot>,
}

impl Access {
    pub fn new(db: Db, proof: Proof) -> Self {
        Self {
            db,
            kept: Kept::under(proof),
        }
    }

    pub async fn snapshot(&self) -> Result<Arc<ZoneSnapshot>> {
        if let Some(kept) = self.kept.current() {
            return Ok(kept);
        }
        let asked = self.kept.moment();
        let fresh = Arc::new(self.load_snapshot().await?);
        self.kept.keep(asked, &fresh);
        Ok(fresh)
    }

    pub fn invalidate(&self) {
        self.kept.forget();
    }

    pub async fn current(&self) -> Result<ZoneSnapshot> {
        self.load_snapshot().await
    }

    pub async fn save_zones(&self, by: &By<'_>, zones: &[NetworkZone]) -> Result<()> {
        let mut tx = self.db.begin();
        let c = tx.conn().await?;
        by.administering(c).await?;
        validate_zones(zones)?;
        let now = unix_now();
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
            .execute(&mut *c)
            .await?;
        }
        tx.commit().await?;
        self.invalidate();
        Ok(())
    }

    pub async fn save_policies(&self, by: &By<'_>, policies: &[ExposurePolicy]) -> Result<()> {
        let mut tx = self.db.begin();
        let c = tx.conn().await?;
        by.administering(c).await?;
        validate_policies(policies)?;
        sqlx::query("DELETE FROM exposure_policies")
            .execute(&mut *c)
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
            .execute(&mut *c)
            .await?;
        }
        tx.commit().await?;
        self.invalidate();
        Ok(())
    }

    pub async fn save_refused(&self, by: &By<'_>, ranges: &[String]) -> Result<()> {
        let mut tx = self.db.begin();
        by.administering(tx.conn().await?).await?;
        let value = refused::stored(ranges)?;
        set_settings(&mut tx, &[(refused::KEY, Some(&value))]).await?;
        tx.commit().await?;
        self.invalidate();
        Ok(())
    }

    async fn load_snapshot(&self) -> Result<ZoneSnapshot> {
        load_zones(&mut *self.db.connection().await?).await
    }
}

const APP_CLOSED_IN: &str = "SELECT EXISTS (SELECT FROM exposure_policies p \
     LEFT JOIN network_zones required ON required.id = p.min_zone_id \
     LEFT JOIN network_zones held ON held.id = $1 \
     WHERE p.target_kind = 'app' AND p.target_id = $2 \
     AND COALESCE(held.rank, -2147483648) < COALESCE(required.rank, 2147483647))";

pub async fn is_app_closed_in(
    connection: &mut PgConnection,
    app: &str,
    zone: &str,
) -> Result<bool> {
    Ok(sqlx::query_scalar(APP_CLOSED_IN)
        .bind(zone)
        .bind(app)
        .fetch_one(connection)
        .await?)
}

pub(crate) const ZONES: &str = "SELECT id, label, rank, cidrs, proxy_header_value \
     FROM network_zones ORDER BY rank ASC, id ASC";
pub(crate) const POLICIES: &str = "SELECT target_kind, target_id, min_zone_id, outside_ui, \
            mask_metadata, allow_cross_zone_write_only \
     FROM exposure_policies ORDER BY target_kind ASC, target_id ASC";

pub(crate) async fn load_zones(connection: &mut PgConnection) -> Result<ZoneSnapshot> {
    let zone_rows = sqlx::query_as::<_, ZoneRow>(ZONES)
        .fetch_all(&mut *connection)
        .await?;
    let policy_rows = sqlx::query_as::<_, PolicyRow>(POLICIES)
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
                return Err(Error::invalid("zones", "invalid CIDR or IP address"));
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
