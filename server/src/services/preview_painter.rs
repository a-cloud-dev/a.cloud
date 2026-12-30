use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

use acloud_files::previews::Previews;
use acloud_platform::PreviewPainter;
use tokio::sync::Semaphore;

use acloud_render::{Kind, Thumbnails, render_in_child};

const SMALL: u32 = 256;
const LARGE: u32 = 1024;
const AT_ONCE: usize = 2;

pub struct ChildPainter {
    permits: Semaphore,
    drawn: Thumbnails,
}

impl ChildPainter {
    pub fn new(thumbnails: PathBuf) -> Self {
        Self {
            permits: Semaphore::new(AT_ONCE),
            drawn: Thumbnails::new(thumbnails),
        }
    }

    async fn painted(&self, picture: &Path, size: u32) -> Option<Vec<u8>> {
        render_in_child(Kind::Picture, picture, size)
            .await
            .inspect_err(|error| tracing::warn!(%error, "a preview picture was not drawn"))
            .ok()
    }
}

impl PreviewPainter for ChildPainter {
    fn small<'a>(
        &'a self,
        picture: &'a Path,
        content: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<Vec<u8>>> + Send + 'a>> {
        Box::pin(async move {
            let draw = async {
                let _permit = self.permits.acquire().await.ok()?;
                self.painted(picture, LARGE).await
            };
            self.drawn.kept(content, LARGE, draw).await
        })
    }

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
