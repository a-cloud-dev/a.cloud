use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;

use acloud_store::{SecretVault, VaultError};

use acloud_core::Cloud;
use acloud_files::previews::Previews;

use crate::{Host, Outside, PreviewPainter};

struct Nothing;

impl SecretVault for Nothing {
    fn seal(&self, _: &str) -> Result<String, VaultError> {
        Err(VaultError)
    }

    fn open(&self, _: &str) -> Result<String, VaultError> {
        Err(VaultError)
    }
}

impl PreviewPainter for Nothing {
    fn small<'a>(
        &'a self,
        _: &'a Path,
        _: &'a str,
        _: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<Vec<u8>>> + Send + 'a>> {
        Box::pin(async { None })
    }

    fn paint<'a>(
        &'a self,
        _: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Option<Previews>> + Send + 'a>> {
        Box::pin(async { None })
    }
}

pub fn without_painter(vault: Arc<dyn SecretVault>) -> Outside {
    Outside {
        vault,
        painter: Arc::new(Nothing),
        public_url: "https://cloud.test/".to_owned(),
    }
}

pub fn host(cloud: &Cloud) -> Host {
    Host::new(cloud, without_painter(Arc::new(Nothing)))
}
