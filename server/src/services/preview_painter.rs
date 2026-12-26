use std::future::Future;
use std::path::Path;
use std::pin::Pin;

use acloud_core::capabilities::PreviewPainter;
use acloud_files::previews::Previews;
use tokio::sync::Semaphore;

use crate::support::render::{Kind, render_in_child};

const SMALL: u32 = 256;
const LARGE: u32 = 1024;
const AT_ONCE: usize = 2;

pub struct ChildPainter {
    permits: Semaphore,
}

impl Default for ChildPainter {
    fn default() -> Self {
        Self {
            permits: Semaphore::new(AT_ONCE),
        }
    }
}

impl ChildPainter {
    async fn painted(&self, picture: &Path, size: u32) -> Option<Vec<u8>> {
        render_in_child(Kind::Picture, picture, size)
            .await
            .inspect_err(|error| tracing::warn!(%error, "a preview picture was not drawn"))
            .ok()
    }
}

impl PreviewPainter for ChildPainter {
    fn paint<'a>(
        &'a self,
        picture: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Option<Previews>> + Send + 'a>> {
        Box::pin(async move {
            let _permit = self.permits.acquire().await.ok()?;
            Some(Previews {
                small: self.painted(picture, SMALL).await?,
                large: self.painted(picture, LARGE).await?,
            })
        })
    }
}
