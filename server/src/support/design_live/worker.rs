use std::io;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

pub const FILE_LIMIT: usize = 8 * 1024 * 1024;
pub const FRAME_LIMIT: usize = 2 * 1024 * 1024;
const REPLY_LIMIT: usize = 18 * 1024 * 1024;
const HEADER_LIMIT: usize = 4096;
const ROUNDTRIP: Duration = Duration::from_secs(8);

pub struct Worker {
    _child: Child,
    input: ChildStdin,
    output: ChildStdout,
}

#[derive(Deserialize)]
pub struct Reply {
    pub status: String,
    pub peer: Option<u32>,
    pub seq: Option<i64>,
    pub code: Option<String>,
    #[serde(default)]
    pub deliveries: Vec<Delivery>,
    #[serde(default)]
    parts: Vec<usize>,
}

#[derive(Deserialize)]
#[serde(tag = "to", rename_all = "lowercase")]
pub enum Delivery {
    Peer { peer: u32 },
    All,
    Others { peer: u32 },
}

impl Delivery {
    pub fn to(&self, recipient: u32) -> bool {
        match self {
            Self::Peer { peer } => *peer == recipient,
            Self::All => true,
            Self::Others { peer } => *peer != recipient,
        }
    }
}

impl Worker {
    pub fn spawn(executable: &Path) -> io::Result<Self> {
        let mut child = Command::new(executable)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        let input = child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("no Design worker input"))?;
        let output = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("no Design worker output"))?;
        Ok(Self {
            _child: child,
            input,
            output,
        })
    }

    pub fn stop(&mut self) {
        let _ = self._child.start_kill();
    }

    pub async fn exchange(
        &mut self,
        mut header: Value,
        chunks: &[&[u8]],
    ) -> io::Result<(Reply, Vec<Vec<u8>>)> {
        header["parts"] = json!(chunks.iter().map(|chunk| chunk.len()).collect::<Vec<_>>());
        let meta = serde_json::to_vec(&header)?;
        tokio::time::timeout(ROUNDTRIP, self.transfer(&meta, chunks))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "Design authority timeout"))?
    }

    async fn transfer(
        &mut self,
        meta: &[u8],
        chunks: &[&[u8]],
    ) -> io::Result<(Reply, Vec<Vec<u8>>)> {
        let size = u32::try_from(meta.len())
            .ok()
            .filter(|len| *len as usize <= HEADER_LIMIT)
            .ok_or_else(|| io::Error::other("invalid Design IPC header"))?;
        self.input.write_u32(size).await?;
        self.input.write_all(meta).await?;
        for chunk in chunks {
            self.input.write_all(chunk).await?;
        }
        self.input.flush().await?;
        let size = self.output.read_u32().await? as usize;
        if !(1..=HEADER_LIMIT).contains(&size) {
            return Err(io::Error::other("Design IPC reply header out of bounds"));
        }
        let mut meta = vec![0; size];
        self.output.read_exact(&mut meta).await?;
        let header: Reply = serde_json::from_slice(&meta)?;
        let total = header
            .parts
            .iter()
            .try_fold(0usize, |total, length| total.checked_add(*length));
        if header.parts.len() > 64 || total.is_none_or(|size| size > REPLY_LIMIT) {
            return Err(io::Error::other("Design IPC reply data out of bounds"));
        }
        let mut frames = Vec::with_capacity(header.parts.len());
        for size in &header.parts {
            let mut frame = vec![0; *size];
            self.output.read_exact(&mut frame).await?;
            frames.push(frame);
        }
        Ok((header, frames))
    }
}
