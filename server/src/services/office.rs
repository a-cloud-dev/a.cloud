use std::path::{Path, PathBuf};

use acloud_office::{
    OfficeError, OfficeKind, OpenMeta, Saved, blank_in_child, checkpoint_in_child, child_program,
    editor_program, open_in_child, save_in_child, split_open,
};
use serde::{Deserialize, Serialize};

use super::worker::{Busy, Slot, Worker};

pub const BLANK_KEY: &str = "blank";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Remembered {
    Ok(OpenMeta),
    Failed { code: String, message: String },
}

pub struct Office {
    program: PathBuf,
    editor: PathBuf,
    worker: Worker,
}

type Fallible<T> = Result<T, OfficeError>;

impl Office {
    pub fn new(program: Option<PathBuf>, editor: Option<PathBuf>, cache: PathBuf) -> Self {
        Self {
            program: program.or_else(|| child_program().ok()).unwrap_or_default(),
            editor: editor.or_else(|| editor_program().ok()).unwrap_or_default(),
            worker: Worker::new(cache),
        }
    }

    async fn slot(&self, user_id: i64) -> Fallible<Slot> {
        self.worker
            .slot(user_id)
            .await
            .map_err(|Busy| OfficeError::Busy)
    }

    fn path(&self, key: &str, suffix: &str) -> PathBuf {
        self.worker.path(key, suffix)
    }

    fn turn(&self, key: &str) -> std::sync::Arc<tokio::sync::Mutex<()>> {
        self.worker.turn(key)
    }

    pub async fn remembered(&self, key: &str) -> Option<Remembered> {
        let bytes = tokio::fs::read(self.path(key, "meta")).await.ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    pub async fn opened(
        &self,
        user_id: i64,
        source: &Path,
        key: &str,
        kind: OfficeKind,
    ) -> Fallible<Remembered> {
        if let Some(known) = self.remembered(key).await {
            return Ok(known);
        }
        let turn = self.turn(key);
        let _alone = turn.lock().await;
        if let Some(known) = self.remembered(key).await {
            return Ok(known);
        }
        let _slot = self.slot(user_id).await?;
        match open_in_child(&self.program, kind, source).await {
            Ok(output) => self.remember_open(key, &output).await,
            Err(
                error @ (OfficeError::Limit(_)
                | OfficeError::Package(_)
                | OfficeError::Unsafe(_)
                | OfficeError::Xml(_)
                | OfficeError::Missing(_)),
            ) => {
                let failed = Remembered::Failed {
                    code: error.code().to_owned(),
                    message: error.to_string(),
                };
                self.store(key, &failed).await?;
                Ok(failed)
            }
            Err(error) => Err(error),
        }
    }

    pub async fn remember_open(&self, key: &str, output: &[u8]) -> Fallible<Remembered> {
        let (meta, _) = split_open(output)?;
        let remembered = Remembered::Ok(meta);
        self.store(key, &remembered).await?;
        Ok(remembered)
    }

    async fn store(&self, key: &str, remembered: &Remembered) -> Fallible<()> {
        let meta = self.path(key, "meta");
        if let Some(parent) = meta.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let json = serde_json::to_vec(remembered).map_err(|e| OfficeError::Model(e.to_string()))?;
        write_atomic(&meta, &json).await
    }

    pub async fn blank_model(&self, user_id: i64, kind: OfficeKind) -> Fallible<String> {
        let key = format!("{BLANK_KEY}-{}", kind.argument());
        let key = key.as_str();
        if self.remembered(key).await.is_none() {
            let _slot = self.slot(user_id).await?;
            let bytes = blank_in_child(&self.program, kind).await?;
            let scratch = self.path(key, "blank");
            write_atomic(&scratch, &bytes).await?;
            let output = open_in_child(&self.program, kind, &scratch).await?;
            self.remember_open(key, &output).await?;
        }
        Ok(key.to_owned())
    }

    pub async fn save(
        &self,
        user_id: i64,
        kind: OfficeKind,
        source: &Path,
        model_json: &[u8],
    ) -> Fallible<Saved> {
        let _slot = self.slot(user_id).await?;
        save_in_child(&self.program, kind, source, model_json).await
    }

    pub async fn checkpoint(
        &self,
        user_id: i64,
        kind: OfficeKind,
        original: &Path,
        ops: &[acloud_office::EditorOp],
    ) -> Fallible<Vec<u8>> {
        let _slot = self.slot(user_id).await?;
        checkpoint_in_child(&self.editor, kind, original, ops).await
    }
}

impl Office {
    pub async fn sweep(&self, blobs: &acloud_core::Blobs) -> u64 {
        self.worker
            .sweep(|key| {
                key.starts_with(BLANK_KEY) || blobs.path(key).is_ok_and(|path| path.exists())
            })
            .await
    }
}

async fn write_atomic(path: &Path, bytes: &[u8]) -> Fallible<()> {
    Ok(super::worker::write_atomic(path, bytes).await?)
}
