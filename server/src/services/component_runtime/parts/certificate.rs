use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use acloud_runtime::Certificates;
use rustls::ServerConfig;
use rustls::pki_types::pem::{self, PemObject};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use webpki::EndEntityCert;

use crate::config::PortsConfig;

type Written = (Option<SystemTime>, Option<SystemTime>);

#[derive(Clone)]
struct Loaded {
    config: Arc<ServerConfig>,
    leaf: CertificateDer<'static>,
}

pub(super) struct Certificate {
    files: Option<(PathBuf, PathBuf)>,
    loaded: Mutex<Option<(Written, Option<Loaded>)>>,
}

impl Certificate {
    pub(super) fn new(settings: &PortsConfig) -> Self {
        Self {
            files: settings.tls_cert.clone().zip(settings.tls_key.clone()),
            loaded: Mutex::default(),
        }
    }

    pub(super) fn is_also_for(&self, host: &str) -> bool {
        let Some(loaded) = self.loaded_now() else {
            return false;
        };
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        let name = ServerName::try_from(bare);
        let leaf = EndEntityCert::try_from(&loaded.leaf);
        name.ok()
            .zip(leaf.ok())
            .is_some_and(|(name, leaf)| leaf.verify_is_valid_for_subject_name(&name).is_ok())
    }

    fn loaded_now(&self) -> Option<Loaded> {
        let (certificate, key) = self.files.as_ref()?;
        let now = (written(certificate), written(key));
        let mut loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        let earlier = match &*loaded {
            Some((at, found)) if *at == now => return found.clone(),
            Some((_, found)) => found.clone(),
            None => None,
        };
        let found = match load(certificate, key) {
            Ok(found) => Some(found),
            Err(error) => {
                tracing::error!(%error, "the certificate for connections of apps cannot be read");
                earlier
            }
        };
        *loaded = Some((now, found.clone()));
        found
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

fn load(certificate: &Path, key: &Path) -> Result<Loaded, TlsError> {
    let certificates: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(certificate)
        .and_then(Iterator::collect)
        .map_err(TlsError::Certificate)?;
    let leaf = certificates
        .first()
        .cloned()
        .ok_or(TlsError::NoCertificate)?;
    let key = PrivateKeyDer::from_pem_file(key).map_err(TlsError::Key)?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(certificates, key)?;
    Ok(Loaded {
        config: Arc::new(config),
        leaf,
    })
}

fn written(path: &Path) -> Option<SystemTime> {
    path.metadata().and_then(|found| found.modified()).ok()
}

impl Certificates for Certificate {
    fn current(&self) -> Option<Arc<ServerConfig>> {
        self.loaded_now().map(|loaded| loaded.config)
    }
}
