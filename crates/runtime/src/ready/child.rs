use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use acloud_sandbox::{Budget, Failure, Job};
use blake3::{Hash, OUT_LEN};

use super::{identity, sealed::MAX_CODE_BYTES};
use crate::{engine, limits::Limits};

const CHILD_BINARY: &str = "acloud-compile";

const INVALID: &str = "invalid";
const BUDGET: Budget = Budget {
    timeout: Duration::from_mins(5),
    max_output_bytes: MAX_CODE_BYTES,
};

#[derive(Debug, thiserror::Error)]
pub(super) enum NotCompiled {
    #[error(transparent)]
    Child(#[from] acloud_sandbox::Error),
    #[error("the compiler ended with {0}")]
    Failed(String),
    #[error("the compiler refuses the app: {0}")]
    Refused(String),
    #[error("the compiler belongs to another version of the server")]
    OtherEngine,
    #[error("the finished code is too large")]
    TooLarge,
}

pub fn compiler_program() -> std::io::Result<PathBuf> {
    acloud_sandbox::child_program(CHILD_BINARY)
}

pub(super) async fn compile(
    program: &Path,
    package: &[u8],
    engine: Hash,
) -> Result<Vec<u8>, NotCompiled> {
    let job = Job {
        arguments: Vec::new(),
        prefix: package.to_vec(),
        input: None,
    };
    let done = acloud_sandbox::run(program, job, &BUDGET).await?;
    if done.stdout.len() as u64 >= MAX_CODE_BYTES {
        return Err(NotCompiled::TooLarge);
    }
    if !done.status.success() {
        let errors = String::from_utf8_lossy(&done.stderr);
        if let Some((INVALID, reason)) = acloud_sandbox::parse_failure(&errors) {
            return Err(NotCompiled::Refused(reason.to_owned()));
        }
        let line = acloud_sandbox::first_line(&errors);
        return Err(NotCompiled::Failed(format!("{}: {line}", done.status)));
    }
    let mut answered = done.stdout;
    let is_ours = answered
        .get(..OUT_LEN)
        .is_some_and(|made_for| made_for == engine.as_bytes());
    if !is_ours {
        return Err(NotCompiled::OtherEngine);
    }
    answered.drain(..OUT_LEN);
    Ok(answered)
}

pub fn compile_package(limits: &Limits) -> Result<Vec<u8>, Failure> {
    let refuse = |code, message: String| Failure { code, message };
    let package = acloud_sandbox::read_limited(limits.max_component_bytes as u64)
        .map_err(|error| refuse("io", error.to_string()))?
        .ok_or_else(|| refuse("toolarge", "the package is too large".to_owned()))?;
    let engine =
        engine::compiler(limits).map_err(|error| refuse("engine", format!("{error:#}")))?;
    let code = engine
        .precompile_component(&package)
        .map_err(|error| refuse(INVALID, format!("{error:#}")))?;
    Ok([identity(&engine).as_bytes().as_slice(), &code].concat())
}
