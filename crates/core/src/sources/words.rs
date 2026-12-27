use std::sync::{Arc, OnceLock};

use acloud_files::blobs::Blobs;
use async_trait::async_trait;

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

    async fn words(&self, blobs: &Blobs, hash: &str, named: (&str, &str))
    -> Result<Option<String>>;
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

    async fn words(&self, blobs: &Blobs, hash: &str, _: (&str, &str)) -> Result<Option<String>> {
        Ok(plain_text(&blobs.start(hash, MAX_TEXT_BYTES).await?))
    }
}

fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, extension)| extension.to_lowercase())
        .unwrap_or_default()
}

fn plain_text(bytes: &[u8]) -> Option<String> {
    let is_binary = bytes.iter().take(BINARY_PROBE).any(|byte| *byte == 0);
    (!is_binary).then(|| String::from_utf8_lossy(bytes).into_owned())
}
