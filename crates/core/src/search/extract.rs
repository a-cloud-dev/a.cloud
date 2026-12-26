use std::future::Future;
use std::path::Path;
use std::pin::Pin;

use tokio::io::AsyncReadExt;

use super::Search;
use super::text::MAX_TEXT_BYTES;
use crate::Result;
use crate::secret::unix_now;

const EXTRACT_GRACE_SECONDS: i64 = 3600;

pub type Extraction<'a> = Pin<Box<dyn Future<Output = Result<Option<String>>> + Send + 'a>>;

pub trait Extractor: Send + Sync {
    fn extract<'a>(&'a self, path: &'a Path, name: &'a str, mime: &'a str) -> Extraction<'a>;
}

const PLAIN_EXTENSIONS: [&str; 34] = [
    "txt", "md", "markdown", "csv", "tsv", "json", "xml", "yaml", "yml", "toml", "ini", "log",
    "ics", "vcf", "rs", "js", "ts", "tsx", "jsx", "py", "java", "go", "c", "h", "cpp", "rb", "php",
    "sh", "sql", "css", "html", "htm", "tex", "rst",
];
const DOCUMENT_EXTENSIONS: [&str; 4] = ["pdf", "docx", "xlsx", "pptx"];
const DOCUMENT_MIMES: [&str; 4] = [
    "application/pdf",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
];
const BINARY_PROBE: usize = 4096;
pub const MAX_DOCUMENT_BYTES: i64 = 64 * 1024 * 1024;

fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, extension)| extension.to_lowercase())
        .unwrap_or_default()
}

pub fn is_plain(name: &str, mime: &str) -> bool {
    mime.starts_with("text/")
        || mime == "application/json"
        || mime == "application/xml"
        || PLAIN_EXTENSIONS.contains(&extension(name).as_str())
}

pub fn is_document(name: &str, mime: &str) -> bool {
    DOCUMENT_MIMES.contains(&mime) || DOCUMENT_EXTENSIONS.contains(&extension(name).as_str())
}

pub async fn read_plain(path: &Path) -> Result<Option<String>> {
    let file = tokio::fs::File::open(path).await?;
    let mut bytes = Vec::new();
    file.take(u64::try_from(MAX_TEXT_BYTES).unwrap_or(u64::MAX))
        .read_to_end(&mut bytes)
        .await?;
    if bytes.iter().take(BINARY_PROBE).any(|byte| *byte == 0) {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

impl Search {
    pub fn set_extractor(&self, extractor: std::sync::Arc<dyn Extractor>) {
        let _ = self.extractor.set(extractor);
    }

    pub(super) async fn text_of_blob(
        &self,
        blob: &str,
        name: &str,
        mime: &str,
    ) -> Result<Option<String>> {
        if let Some(cached) = self.cached_text(blob).await? {
            return Ok(Some(cached));
        }
        let path = self.files.blobs().local(blob).await?;
        let text = if is_plain(name, mime) {
            read_plain(&path).await?
        } else if is_document(name, mime) {
            match self.extractor.get() {
                Some(extractor) => extractor.extract(&path, name, mime).await?,
                None => None,
            }
        } else {
            None
        };
        if let Some(text) = &text {
            self.cache_text(blob, text).await?;
        }
        Ok(text)
    }

    async fn cached_text(&self, blob: &str) -> Result<Option<String>> {
        Ok(
            sqlx::query_scalar("SELECT body FROM search_extract_cache WHERE blob = $1")
                .bind(blob)
                .fetch_optional(&self.db)
                .await?,
        )
    }

    async fn cache_text(&self, blob: &str, text: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO search_extract_cache (blob, body, extracted_at) VALUES ($1, $2, $3)
             ON CONFLICT (blob) DO NOTHING",
        )
        .bind(blob)
        .bind(text)
        .bind(unix_now())
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn sweep_extract_cache(&self) -> Result<u64> {
        crate::batches::drain(|| self.sweep_extract_batch()).await
    }

    async fn sweep_extract_batch(&self) -> Result<u64> {
        Ok(sqlx::query(
            "DELETE FROM search_extract_cache WHERE blob IN (
               SELECT c.blob FROM search_extract_cache c
               WHERE NOT EXISTS (SELECT 1 FROM search_doc d WHERE d.content_key = c.blob)
                 AND c.extracted_at < $1
               LIMIT $2 FOR UPDATE SKIP LOCKED)",
        )
        .bind(unix_now() - EXTRACT_GRACE_SECONDS)
        .bind(crate::batches::BATCH)
        .execute(&self.db)
        .await?
        .rows_affected())
    }
}
