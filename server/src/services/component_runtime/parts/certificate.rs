use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use acloud_runtime::Certificates;
use rustls::ServerConfig;
use rustls::pki_types::pem::{self, PemObject};
use rustls::pki_types::{CertificateDer, PrivateKeyDer};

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

#[derive(Debug, thiserror::Error)]
enum TlsError {
    #[error("the certificate file cannot be read: {0}")]
    Certificate(pem::Error),
    #[error("the certificate file holds no certificate")]
    NoCertificate,
    #[error("the key file cannot be read: {0}")]
    Key(pem::Error),
    #[error("the certificate and key do not form a usable pair: {0}")]
    Rejected(#[from] rustls::Error),
}

fn server_config(certificate: &Path, key: &Path) -> Result<Arc<ServerConfig>, TlsError> {
    let certificates: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(certificate)
        .and_then(Iterator::collect)
        .map_err(TlsError::Certificate)?;
    if certificates.is_empty() {
        return Err(TlsError::NoCertificate);
    }
    let key = PrivateKeyDer::from_pem_file(key).map_err(TlsError::Key)?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(certificates, key)?;
    Ok(Arc::new(config))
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
        let config = match server_config(certificate, key) {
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
