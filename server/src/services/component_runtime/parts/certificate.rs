use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use acloud_mail::tls::{self, ServerConfig};
use acloud_runtime::Certificates;

use crate::config::PortsConfig;

type Written = (Option<SystemTime>, Option<SystemTime>);

pub(super) struct Certificate {
    files: Option<(PathBuf, PathBuf)>,
    loaded: Mutex<Option<(Written, Option<Arc<ServerConfig>>)>>,
}

impl Certificate {
    pub(super) fn new(settings: &PortsConfig) -> Self {
        Self {
            files: settings.tls_cert.clone().zip(settings.tls_key.clone()),
            loaded: Mutex::default(),
        }
    }
}

fn written(path: &Path) -> Option<SystemTime> {
    path.metadata().and_then(|found| found.modified()).ok()
}

impl Certificates for Certificate {
    fn current(&self) -> Option<Arc<ServerConfig>> {
        let (certificate, key) = self.files.as_ref()?;
        let now = (written(certificate), written(key));
        let mut loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        let earlier = match &*loaded {
            Some((at, config)) if *at == now => return config.clone(),
            Some((_, config)) => config.clone(),
            None => None,
        };
        let config = match tls::server_config(certificate, key) {
            Ok(config) => Some(config),
            Err(error) => {
                tracing::error!(%error, "the certificate for connections of apps cannot be read");
                earlier
            }
        };
        *loaded = Some((now, config.clone()));
        config
    }
}
