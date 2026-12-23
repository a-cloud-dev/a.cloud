use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use acloud_core::Cloud;
use tokio::sync::OnceCell;

use crate::signer::Signer;
use crate::sync::{Conns, Hub, Typing};

use crate::config::MatrixConfig;
use crate::error::{ApiError, ApiResult};
use crate::limits::Limits;

const NAME_TTL: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub struct Matrix {
    pub cloud: Cloud,
    pub config: Arc<MatrixConfig>,
    pub limits: Limits,
    pub hub: Hub,
    pub typing: Typing,
    pub conns: Conns,
    started: Arc<std::sync::atomic::AtomicBool>,
    name: Arc<Mutex<Option<(Instant, bool, String)>>>,
    signer: Arc<OnceCell<Arc<Signer>>>,
}

impl Matrix {
    pub fn new(cloud: Cloud, config: MatrixConfig) -> Self {
        Self {
            cloud,
            config: Arc::new(config),
            limits: Limits::new(),
            hub: Hub::default(),
            typing: Typing::default(),
            conns: Conns::default(),
            started: Arc::default(),
            name: Arc::default(),
            signer: Arc::default(),
        }
    }

    pub(crate) fn beside(other: &Self, config: MatrixConfig) -> Self {
        Self {
            typing: other.typing.clone(),
            hub: other.hub.clone(),
            ..Self::new(other.cloud.clone(), config)
        }
    }

    pub fn start_hub(&self) {
        if !self.started.swap(true, std::sync::atomic::Ordering::AcqRel) {
            self.hub.spawn(self.cloud.chat.clone());
        }
    }

    pub async fn signer(&self) -> ApiResult<Arc<Signer>> {
        self.signer
            .get_or_try_init(|| async {
                let key = self.cloud.chat.signing_key().await?;
                Signer::from_seed(&key.key_id, &key.seed).map(Arc::new)
            })
            .await
            .cloned()
    }

    pub async fn server_name(&self) -> ApiResult<String> {
        let cached = self
            .name
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some((read, locked, name)) = cached
            && (locked || read.elapsed() < NAME_TTL)
        {
            return Ok(name);
        }
        let found = self
            .cloud
            .chat
            .ensure_server_name(&self.config.public_url)
            .await
            .map_err(|error| {
                tracing::error!(%error, "the chat server name is not available");
                ApiError::chat_disabled()
            })?;
        *self.name.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((Instant::now(), found.is_locked(), found.server_name.clone()));
        Ok(found.server_name)
    }
}
