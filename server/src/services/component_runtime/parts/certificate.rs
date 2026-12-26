use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use acloud_runtime::Certificates;
use rustls::ServerConfig;
use rustls::pki_types::pem::{self, PemObject};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use webpki::EndEntityCert;
use x509_parser::certificate::X509Certificate;
use x509_parser::extensions::GeneralName;
use x509_parser::prelude::FromDer;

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
            Ok(found) => {
                let before = earlier.as_ref().map(|loaded| &loaded.leaf);
                if let Some(Renewal { names, until }) = renewal(before, &found.leaf) {
                    tracing::info!(%names, %until, "a new certificate for connections of apps is in use");
                }
                Some(found)
            }
            Err(error) => {
                tracing::error!(%error, "the certificate for connections of apps cannot be read");
                earlier
            }
        };
        *loaded = Some((now, found.clone()));
        found
    }
}

struct Renewal {
    names: String,
    until: String,
}

fn renewal(before: Option<&CertificateDer<'_>>, now: &CertificateDer<'_>) -> Option<Renewal> {
    before.filter(|before| *before != now)?;
    let (_, read) = X509Certificate::from_der(now).ok()?;
    let listed = read.subject_alternative_name().ok().flatten();
    let hosts: Vec<&str> = listed
        .iter()
        .flat_map(|names| &names.value.general_names)
        .filter_map(|name| match name {
            GeneralName::DNSName(host) => Some(*host),
            _ => None,
        })
        .collect();
    let names = if hosts.is_empty() {
        read.subject().to_string()
    } else {
        hosts.join(", ")
    };
    Some(Renewal {
        names,
        until: read.validity().not_after.to_string(),
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    fn made_for(host: &str, year: i32) -> CertificateDer<'static> {
        let key = rcgen::KeyPair::generate().expect("a key");
        let mut wanted = rcgen::CertificateParams::new(vec![host.to_owned()]).expect("a name");
        wanted.not_after = rcgen::date_time_ymd(year, 3, 9);
        wanted.self_signed(&key).expect("signed").der().clone()
    }

    #[test]
    fn a_renewed_certificate_is_told_with_its_name_and_end() {
        let first = made_for("mail.example.org", 2031);
        let renewed = made_for("post.example.org", 2032);

        let told = renewal(Some(&first), &renewed).expect("something new");

        assert_eq!(told.names, "post.example.org");
        assert!(told.until.starts_with("Mar  9") && told.until.contains("2032"));
        assert!(renewal(Some(&first), &first).is_none());
        assert!(renewal(None, &first).is_none());
    }
}
