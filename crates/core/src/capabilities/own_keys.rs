use std::sync::{Arc, LazyLock};

use aws_lc_rs::encoding::{AsDer, Pkcs8V1Der, PublicKeyX509Der};
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::rsa::{KeyPair, KeySize};
use aws_lc_rs::signature::{KeyPair as _, RSA_PKCS1_SHA256};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tokio::sync::Semaphore;

use super::allowance::Spent;
use super::secrets::checked;
use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};

const PUBLIC: &str = "SELECT public FROM plugin_keys
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3";
const SEALED: &str = "SELECT sealed FROM plugin_keys
    WHERE tenant = $1 AND plugin_id = $2 AND name = $3";
const KEEP_FIRST: &str = "INSERT INTO plugin_keys
        (tenant, plugin_id, name, sealed, public, created_at)
    VALUES ($1, $2, $3, $4, $5, (extract(epoch FROM clock_timestamp()) * 1000000)::bigint)
    ON CONFLICT (tenant, plugin_id, name) DO NOTHING";
const MOST_SIGNED: usize = 64 * 1024;

static SEATS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| {
    let cores = std::thread::available_parallelism().map_or(2, usize::from);
    Arc::new(Semaphore::new((cores / 2).max(1)))
});

struct Made {
    private: String,
    public: String,
}

fn not_own(name: &str) -> CapabilityError {
    CapabilityError::Invalid(format!(
        "Declare [signing.{name}] with kind = \"rsa-sha256\" in plugin.toml to sign with a key of your own."
    ))
}

async fn apart<T: Send + 'static>(
    work: impl FnOnce() -> Option<T> + Send + 'static,
) -> CapabilityResult<T> {
    let seat = SEATS.clone().acquire_owned().await;
    let seat = seat.map_err(|_| CapabilityError::Unavailable)?;
    let done = tokio::task::spawn_blocking(move || {
        let _seat = seat;
        work()
    })
    .await;
    done.ok().flatten().ok_or(CapabilityError::Unavailable)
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

impl Capabilities {
    pub async fn sign(
        &self,
        invocation: &Invocation,
        name: &str,
        content: Vec<u8>,
    ) -> CapabilityResult<Vec<u8>> {
        if content.len() > MOST_SIGNED {
            return Err(CapabilityError::Invalid("64 KiB are signed at most".into()));
        }
        self.require_own(invocation, name).await?;
        let sealed = self.kept_key(SEALED, invocation, name).await?;
        let sealed = sealed.ok_or(CapabilityError::NotFound)?;
        self.spend(invocation, Spent::Signature)?;
        let private = self
            .vault()?
            .open(&sealed)
            .map_err(|_| CapabilityError::Unavailable)?;
        apart(move || signed(&private, &content)).await
    }

    pub async fn public_key(
        &self,
        invocation: &Invocation,
        name: &str,
    ) -> CapabilityResult<String> {
        self.require_own(invocation, name).await?;
        if let Some(public) = self.kept_key(PUBLIC, invocation, name).await? {
            return Ok(public);
        }
        self.make_key(invocation, name).await
    }

    async fn require_own(&self, invocation: &Invocation, name: &str) -> CapabilityResult<()> {
        let key = self.signing_key(invocation, name).await?;
        let key = key.filter(|key| key.is_own).ok_or_else(|| not_own(name))?;
        if key.is_granted {
            Ok(())
        } else {
            Err(CapabilityError::Denied)
        }
    }

    async fn kept_key(
        &self,
        query: &'static str,
        invocation: &Invocation,
        name: &str,
    ) -> CapabilityResult<Option<String>> {
        Ok(sqlx::query_scalar(query)
            .bind(&invocation.tenant)
            .bind(&invocation.plugin)
            .bind(checked(name)?)
            .fetch_optional(&self.db)
            .await?)
    }

    async fn make_key(&self, invocation: &Invocation, name: &str) -> CapabilityResult<String> {
        self.spend(invocation, Spent::Key)?;
        let made = apart(made).await?;
        let sealed = self.seal_secret(&made.private)?;
        sqlx::query(KEEP_FIRST)
            .bind(&invocation.tenant)
            .bind(&invocation.plugin)
            .bind(name)
            .bind(sealed)
            .bind(made.public)
            .execute(&self.db)
            .await?;
        let kept = self.kept_key(PUBLIC, invocation, name).await?;
        kept.ok_or(CapabilityError::Unavailable)
    }
}
