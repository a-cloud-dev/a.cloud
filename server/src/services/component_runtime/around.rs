use std::sync::{Arc, OnceLock};

use acloud_core::Cloud;
use acloud_platform::{Host, Outside};
use acloud_store::{SecretVault, VaultError};
use futures_util::future::BoxFuture;
use laravel::{Application, task};

use super::surroundings::{Ports, Settings, Surroundings};
use crate::config::{ClusterConfig, PortsConfig, kept_ports};
use crate::identity::vault;
use crate::services::ChildPainter;

#[derive(Clone, Default)]
pub(super) struct Around {
    app: Arc<OnceLock<Application>>,
}

impl Around {
    pub(super) fn attach(&self, app: &Application) {
        self.app.get_or_init(|| app.clone());
    }
}

impl Surroundings for Around {
    fn spawn(&self, work: BoxFuture<'static, ()>) {
        drop(task::spawn(work));
    }

    fn within<'a>(&'a self, call: BoxFuture<'a, ()>) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            if let Some(app) = self.app.get() {
                app.scope(async || call.await).await;
            }
        })
    }

    fn seal(&self, plain: &str) -> Result<String, VaultError> {
        AppKeyVault.seal(plain)
    }

    fn open(&self, sealed: &str) -> Result<String, VaultError> {
        AppKeyVault.open(sealed)
    }
}

struct AppKeyVault;

impl SecretVault for AppKeyVault {
    fn seal(&self, plain: &str) -> Result<String, VaultError> {
        vault::seal(plain).map_err(|error| {
            tracing::error!(%error, "cannot seal a plugin secret");
            VaultError
        })
    }

    fn open(&self, sealed: &str) -> Result<String, VaultError> {
        vault::open(sealed).map_err(|error| {
            tracing::error!(%error, "cannot open a plugin secret");
            VaultError
        })
    }
}

pub(super) fn settings() -> Settings {
    let config = laravel::config();
    let ports = config.section::<PortsConfig>();
    Settings {
        public_url: config.app.url.clone(),
        ports: Ports {
            host: ports.host.clone(),
            certificate: ports.tls_cert.clone().zip(ports.tls_key.clone()),
            kept: kept_ports(),
        },
        fixed_zone: config.section::<ClusterConfig>().effective_zone(),
    }
}

pub(super) fn host(cloud: &Cloud) -> Host {
    Host::new(
        cloud,
        Outside {
            vault: Arc::new(AppKeyVault),
            painter: Arc::new(ChildPainter::default()),
            public_url: laravel::config().app.url.clone(),
        },
    )
}
