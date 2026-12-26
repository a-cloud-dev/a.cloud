use std::path::Path;
use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use tokio::io::AsyncReadExt;

use crate::Result;

const MAX_TEXT_BYTES: u64 = 2 * 1024 * 1024;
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

#[async_trait]
pub trait Extractor: Send + Sync {
    async fn extract(&self, path: &Path, name: &str, mime: &str) -> Result<Option<String>>;
}

#[derive(Clone, Default)]
pub struct Extractors(Arc<OnceLock<Arc<dyn Extractor>>>);

impl Extractors {
    pub fn use_one(&self, extractor: Arc<dyn Extractor>) {
        let _ = self.0.set(extractor);
    }

    pub(super) async fn text(&self, path: &Path, name: &str, mime: &str) -> Result<Option<String>> {
        if is_plain(name, mime) {
            return read_plain(path).await;
        }
        match self.0.get() {
            Some(extractor) if is_document(name, mime) => extractor.extract(path, name, mime).await,
            _ => Ok(None),
        }
    }
}

fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, extension)| extension.to_lowercase())
        .unwrap_or_default()
}

fn is_plain(name: &str, mime: &str) -> bool {
    mime.starts_with("text/")
        || mime == "application/json"
        || mime == "application/xml"
        || PLAIN_EXTENSIONS.contains(&extension(name).as_str())
}

fn is_document(name: &str, mime: &str) -> bool {
    DOCUMENT_MIMES.contains(&mime) || DOCUMENT_EXTENSIONS.contains(&extension(name).as_str())
}

pub(super) fn has_text(name: &str, mime: &str) -> bool {
    is_plain(name, mime) || is_document(name, mime)
}

async fn read_plain(path: &Path) -> Result<Option<String>> {
    let file = tokio::fs::File::open(path).await?;
    let mut bytes = Vec::new();
    file.take(MAX_TEXT_BYTES).read_to_end(&mut bytes).await?;
    if bytes.iter().take(BINARY_PROBE).any(|byte| *byte == 0) {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}
