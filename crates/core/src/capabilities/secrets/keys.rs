use std::sync::{Arc, LazyLock};

use aws_lc_rs::encoding::{AsDer, Pkcs8V1Der, PublicKeyX509Der};
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::rsa::{KeyPair, KeySize};
use aws_lc_rs::signature::{KeyPair as _, RSA_PKCS1_SHA256};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::signing::declared_key;
use super::{Vault, checked};
use crate::capabilities::allowance::{Allowance, Spent};
use crate::capabilities::audit::record;
use crate::capabilities::settings::require_operator;
use crate::capabilities::{CapabilityError, CapabilityResult, Invocation};

const PUBLIC: &str = "SELECT public FROM plugin_keys
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3";
const SEALED: &str = "SELECT sealed FROM plugin_keys
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3";
const KEEP_FIRST: &str = "INSERT INTO plugin_keys
        (tenant, plugin_id, name, sealed, public, created_at)
    VALUES ($1, $2, $3, $4, $5, (extract(epoch FROM clock_timestamp()) * 1000000)::bigint)
    ON CONFLICT (tenant, plugin_id, name) DO NOTHING";
const MADE: &str = "SELECT tenant, name, public, created_at / 1000000 AS created_at
    FROM plugin_keys WHERE plugin_id = $1 ORDER BY name, tenant";
const DELETE: &str = "DELETE FROM plugin_keys
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3";
const MOST_SIGNED: usize = 64 * 1024;

static SIGNERS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| {
    let cores = std::thread::available_parallelism().map_or(2, usize::from);
    Arc::new(Semaphore::new((cores / 2).max(1)))
});
static MAKERS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(1)));

struct Made {
    private: String,
    public: String,
}

fn not_own(name: &str) -> CapabilityError {
    CapabilityError::Invalid(format!(
        "Declare [signing.{name}] with kind = \"rsa-sha256\" in plugin.toml to sign with a key of your own."
    ))
}

async fn seat(seats: &Arc<Semaphore>) -> CapabilityResult<OwnedSemaphorePermit> {
    let seat = seats.clone().acquire_owned().await;
    seat.map_err(|_| CapabilityError::Unavailable)
}

async fn apart<T: Send + 'static>(
    seat: OwnedSemaphorePermit,
    work: impl FnOnce() -> Option<T> + Send + 'static,
) -> CapabilityResult<T> {
    let done = tokio::task::spawn_blocking(move || {
        let _seat = seat;
        work()
    })
    .await;
    done.ok().flatten().ok_or(CapabilityError::Unavailable)
}

fn bound_to(by: &Invocation, name: &str) -> String {
    let (tenant, plugin) = (&by.tenant, &by.plugin);
    format!("signing\n{tenant}\n{plugin}\n{name}\n")
}

fn made() -> Option<Made> {
    let pair = KeyPair::generate(KeySize::Rsa2048).ok()?;
    let private: Pkcs8V1Der<'_> = pair.as_der().ok()?;
    let public: PublicKeyX509Der<'_> = pair.public_key().as_der().ok()?;
    Some(Made {
        private: STANDARD.encode(private.as_ref()),
        public: STANDARD.encode(public.as_ref()),
    })
}

fn signed(private: &str, content: &[u8]) -> Option<Vec<u8>> {
    let pair = KeyPair::from_pkcs8(&STANDARD.decode(private).ok()?).ok()?;
    let mut signature = vec![0; pair.public_modulus_len()];
    let random = SystemRandom::new();
    pair.sign(&RSA_PKCS1_SHA256, &random, content, &mut signature)
        .ok()?;
    Some(signature)
}

#[derive(Debug, sqlx::FromRow)]
pub struct MadeKey {
    pub tenant: String,
    pub name: String,
    pub public: String,
    pub created_at: i64,
}

#[derive(Clone)]
pub struct OwnKeys {
    db: PgPool,
    vault: Vault,
    allowance: Allowance,
}

pub async fn made_by(c: &mut PgConnection, plugin: &str) -> crate::Result<Vec<MadeKey>> {
    Ok(sqlx::query_as(MADE).bind(plugin).fetch_all(c).await?)
}

impl OwnKeys {
    pub(in crate::capabilities) fn new(db: PgPool, vault: Vault) -> Self {
        Self {
            db,
            vault,
            allowance: Allowance::default(),
        }
    }

    pub async fn sign(
        &self,
        by: &Invocation,
        name: &str,
        content: Vec<u8>,
    ) -> CapabilityResult<Vec<u8>> {
        if content.len() > MOST_SIGNED {
            return Err(CapabilityError::Invalid("64 KiB are signed at most".into()));
        }
        self.require_own(by, name).await?;
        let sealed = self.kept(SEALED, by, name).await?;
        let sealed = sealed.ok_or(CapabilityError::NotFound)?;
        self.allowance.spend(by, Spent::Signature)?;
        let seat = seat(&SIGNERS).await?;
        self.require_own(by, name).await?;
        let private = self.opened(by, name, &sealed)?;
        apart(seat, move || signed(&private, &content)).await
    }

    fn opened(&self, by: &Invocation, name: &str, sealed: &str) -> CapabilityResult<String> {
        let opened = self.vault.open(sealed)?;
        let private = opened.strip_prefix(&bound_to(by, name));
        let private = private.ok_or(CapabilityError::Unavailable)?;
        Ok(private.to_owned())
    }

    pub async fn public(&self, by: &Invocation, name: &str) -> CapabilityResult<String> {
        self.require_own(by, name).await?;
        if let Some(public) = self.kept(PUBLIC, by, name).await? {
            return Ok(public);
        }
        self.make(by, name).await
    }

    async fn require_own(&self, by: &Invocation, name: &str) -> CapabilityResult<()> {
        let key = declared_key(&mut *self.db.acquire().await?, by, name).await?;
        let key = key.filter(|key| key.is_own).ok_or_else(|| not_own(name))?;
        if key.is_granted {
            Ok(())
        } else {
            Err(CapabilityError::Denied)
        }
    }

    async fn kept(
        &self,
        query: &'static str,
        by: &Invocation,
        name: &str,
    ) -> CapabilityResult<Option<String>> {
        Ok(sqlx::query_scalar(query)
            .bind(&by.tenant)
            .bind(&by.plugin)
            .bind(checked(name)?)
            .fetch_optional(&self.db)
            .await?)
    }

    async fn make(&self, by: &Invocation, name: &str) -> CapabilityResult<String> {
        self.allowance.spend(by, Spent::Key)?;
        let seat = seat(&MAKERS).await?;
        self.require_own(by, name).await?;
        if let Some(public) = self.kept(PUBLIC, by, name).await? {
            return Ok(public);
        }
        let made = apart(seat, made).await?;
        self.keep_first(by, name, made).await?;
        let kept = self.kept(PUBLIC, by, name).await?;
        kept.ok_or(CapabilityError::Unavailable)
    }

    async fn keep_first(&self, by: &Invocation, name: &str, made: Made) -> CapabilityResult<()> {
        let bound = bound_to(by, name) + &made.private;
        let sealed = self.vault.seal(&bound)?;
        let mut tx = self.db.begin().await?;
        let kept = sqlx::query(KEEP_FIRST)
            .bind(&by.tenant)
            .bind(&by.plugin)
            .bind(name)
            .bind(sealed)
            .bind(made.public)
            .execute(&mut *tx)
            .await?;
        if kept.rows_affected() == 1 {
            let details = json!({ "name": name, "tenant": by.tenant });
            let plugin = &by.plugin;
            record(&mut tx, None, "component.key_create", plugin, details).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn delete(
        &self,
        (tenant, plugin, name): (&str, &str, &str),
        operator: i64,
    ) -> CapabilityResult<()> {
        let mut tx = self.db.begin().await?;
        require_operator(&mut tx, operator).await?;
        let deleted = sqlx::query(DELETE)
            .bind(tenant)
            .bind(plugin)
            .bind(checked(name)?)
            .execute(&mut *tx)
            .await?;
        if deleted.rows_affected() == 0 {
            return Err(CapabilityError::NotFound);
        }
        let details = json!({ "tenant": tenant, "name": name });
        record(
            &mut tx,
            Some(operator),
            "component.key_delete",
            plugin,
            details,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
