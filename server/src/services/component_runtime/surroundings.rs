use std::{path::PathBuf, sync::Arc};

use acloud_store::{SecretVault, VaultError};
use futures_util::future::BoxFuture;
use tokio::sync::oneshot;

pub(crate) trait Surroundings: Send + Sync + 'static {
    fn spawn(&self, task: BoxFuture<'static, ()>);
    fn within<'a>(&'a self, call: BoxFuture<'a, ()>) -> BoxFuture<'a, ()>;
    fn seal(&self, plain: &str) -> Result<String, VaultError>;
    fn open(&self, sealed: &str) -> Result<String, VaultError>;
    fn release(&self);
}

pub(crate) struct Settings {
    pub(crate) public_url: String,
    pub(crate) ports: Ports,
    pub(crate) fixed_zone: Option<String>,
}

#[derive(Clone)]
pub(crate) struct Ports {
    pub(crate) host: String,
    pub(crate) certificate: Option<(PathBuf, PathBuf)>,
    pub(crate) kept: [u16; 2],
}

pub(super) struct Vault(pub(super) Arc<dyn Surroundings>);

impl SecretVault for Vault {
    fn seal(&self, plain: &str) -> Result<String, VaultError> {
        self.0.seal(plain)
    }

    fn open(&self, sealed: &str) -> Result<String, VaultError> {
        self.0.open(sealed)
    }
}

pub(super) struct Lost;

pub(super) fn apart<T: Send + 'static>(
    around: &dyn Surroundings,
    task: impl Future<Output = T> + Send + 'static,
) -> impl Future<Output = Result<T, Lost>> + Send {
    let (done, outcome) = oneshot::channel();
    let task = Box::pin(task);
    around.spawn(Box::pin(async move {
        let _ = done.send(task.await);
    }));
    async move { outcome.await.map_err(|_| Lost) }
}

pub(super) async fn inside<T: Send>(
    around: &dyn Surroundings,
    call: impl Future<Output = T> + Send,
) -> Option<T> {
    let mut outcome = None;
    around
        .within(Box::pin(async { outcome = Some(call.await) }))
        .await;
    outcome
}
