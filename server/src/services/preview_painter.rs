use std::convert::Infallible;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

use acloud_files::previews::Previews;
use acloud_platform::PreviewPainter;
use tokio::sync::Semaphore;

use acloud_render::{Kind, Thumbnails, Visitor, Wanted, can_thumbnail, render_in_child};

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
    fn draws(&self, mime: &str, size: i64) -> bool {
        can_thumbnail(mime, size)
    }

    fn places(&self) -> usize {
        AT_ONCE
    }

    fn kept<'a>(
        &'a self,
        content: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<Vec<u8>>> + Send + 'a>> {
        Box::pin(self.drawn.drawn_before(content, LARGE))
    }

    fn small<'a>(
        &'a self,
        picture: &'a Path,
        content: &'a str,
        mime: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<Vec<u8>>> + Send + 'a>> {
        Box::pin(async move {
            let _permit = self.permits.acquire().await.ok()?;
            let wanted = Wanted {
                visitor: Visitor::Person(0),
                content,
                mime,
                size: LARGE,
                is_remote: false,
            };
            let source = std::future::ready(Ok::<_, Infallible>(picture.to_owned()));
            let drawn = self.drawn.get(wanted, source).await;
            drawn
                .inspect_err(|error| tracing::warn!(%error, "a picture was not drawn"))
                .ok()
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

#[cfg(test)]
#[path = "preview_painter_tests.rs"]
mod tests;
