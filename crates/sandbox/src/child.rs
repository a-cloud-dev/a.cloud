use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

use crate::enter::{ALLOW_UNCONFINED, UNCONFINED_NOTICE, allow_unconfined};

const STDERR_BYTES: u64 = 4096;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the child took too long")]
    TimedOut,
    #[error("the child could not run: {0}")]
    Io(#[from] std::io::Error),
}

pub struct Job<'a> {
    pub arguments: Vec<String>,
    pub prefix: Vec<u8>,
    pub input: Option<&'a Path>,
}

pub struct Budget {
    pub timeout: Duration,
    pub max_output_bytes: u64,
}

pub struct Completed {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

#[cfg(debug_assertions)]
pub fn child_program(binary: &str) -> std::io::Result<PathBuf> {
    const BUILD_DIRECTORY_DEPTH: usize = 5;
    let current = std::env::current_exe()?;
    let beside = current.with_file_name(binary);

    Ok(current
        .ancestors()
        .skip(1)
        .take(BUILD_DIRECTORY_DEPTH)
        .map(|directory| directory.join(binary))
        .find(|path| path.is_file())
        .unwrap_or(beside))
}

#[cfg(not(debug_assertions))]
pub fn child_program(binary: &str) -> std::io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name(binary))
}

pub async fn run(program: &Path, job: Job<'_>, budget: &Budget) -> Result<Completed, Error> {
    let mut command = Command::new(program);
    command
        .args(&job.arguments)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if allow_unconfined() {
        command.env(ALLOW_UNCONFINED, "1");
    }
    let mut child = command.spawn()?;
    let mut stdin = child.stdin.take();
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let outcome = tokio::time::timeout(budget.timeout, async {
        let feed = feed(stdin.take(), &job);
        let collect = async {
            let mut out = Vec::new();
            let mut errors = Vec::new();
            if let Some(stream) = stdout.as_mut() {
                stream
                    .take(budget.max_output_bytes)
                    .read_to_end(&mut out)
                    .await?;
            }
            if let Some(stream) = stderr.as_mut() {
                stream.take(STDERR_BYTES).read_to_end(&mut errors).await?;
            }
            Ok::<_, std::io::Error>((out, errors))
        };
        let (_, collected) = tokio::join!(feed, collect);
        let (out, errors) = collected?;
        let status = child.wait().await?;
        Ok::<_, std::io::Error>((status, out, errors))
    })
    .await;
    match outcome {
        Err(_) => Err(Error::TimedOut),
        Ok(Err(error)) => Err(error.into()),
        Ok(Ok((status, stdout, stderr))) => {
            note_unconfined(&stderr);
            Ok(Completed {
                status,
                stdout,
                stderr,
            })
        }
    }
}

async fn feed(stdin: Option<tokio::process::ChildStdin>, job: &Job<'_>) {
    if let Some(mut pipe) = stdin {
        let _ = pipe.write_all(&job.prefix).await;
        if let Some(path) = job.input
            && let Ok(mut file) = tokio::fs::File::open(path).await
        {
            let _ = tokio::io::copy(&mut file, &mut pipe).await;
        }
        let _ = pipe.shutdown().await;
    }
}

fn note_unconfined(errors: &[u8]) {
    static NOTED: std::sync::Once = std::sync::Once::new();
    let text = String::from_utf8_lossy(errors);
    let reason = text
        .lines()
        .find_map(|line| line.strip_prefix(UNCONFINED_NOTICE));
    if let Some(reason) = reason {
        NOTED.call_once(|| {
            tracing::warn!(%reason, "a program for previews runs without Landlock: taken over by a harmful file it could delete files of the server and take over the server");
        });
    }
}
