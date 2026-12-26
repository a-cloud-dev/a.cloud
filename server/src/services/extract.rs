use std::path::Path;

use acloud_core::sources::Reader;
use acloud_extract::{Kind, extract_in_child};
use async_trait::async_trait;

pub struct Documents;

#[async_trait]
impl Reader for Documents {
    fn reads(&self, name: &str, mime: &str) -> bool {
        Kind::of(name, mime).is_some()
    }

    async fn words(
        &self,
        path: &Path,
        name: &str,
        mime: &str,
    ) -> acloud_base::Result<Option<String>> {
        let Some(kind) = Kind::of(name, mime) else {
            return Ok(None);
        };
        match extract_in_child(kind, path).await {
            Ok(text) => Ok(Some(text)),
            Err(error) => {
                tracing::warn!(%error, name, "text could not be extracted for the search index");
                Ok(None)
            }
        }
    }
}
