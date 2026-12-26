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
const BINARY_PROBE: usize = 4096;

#[async_trait]
pub trait Reader: Send + Sync {
    fn reads(&self, name: &str, mime: &str) -> bool;

    async fn words(&self, path: &Path, name: &str, mime: &str) -> Result<Option<String>>;
}

#[derive(Clone, Default)]
pub struct Readers(Arc<OnceLock<Arc<dyn Reader>>>);

struct PlainText;

impl Readers {
    pub fn use_reader(&self, reader: Arc<dyn Reader>) {
        let _ = self.0.set(reader);
    }

    pub(super) fn of(&self, name: &str, mime: &str) -> Option<&dyn Reader> {
        let plain: &dyn Reader = &PlainText;
        let documents = self.0.get().map(AsRef::as_ref);
        let mut all = [plain].into_iter().chain(documents);
        all.find(|reader| reader.reads(name, mime))
    }
}

#[async_trait]
impl Reader for PlainText {
    fn reads(&self, name: &str, mime: &str) -> bool {
        mime.starts_with("text/")
            || mime == "application/json"
            || mime == "application/xml"
            || PLAIN_EXTENSIONS.contains(&extension(name).as_str())
    }

    async fn words(&self, path: &Path, _: &str, _: &str) -> Result<Option<String>> {
        read_plain(path).await
    }
}

fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, extension)| extension.to_lowercase())
        .unwrap_or_default()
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
