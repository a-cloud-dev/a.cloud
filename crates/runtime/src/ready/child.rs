use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use acloud_sandbox::{Budget, Failure};
use blake3::{Hash, OUT_LEN};

use super::{identity, sealed::MAX_CODE_BYTES};
use crate::{
    engine,
    helper::{self, Ended, INVALID, TOO_LARGE},
    limits::Limits,
};

const CHILD_BINARY: &str = "acloud-compile";
const OTHER_ENGINE: &str = "the compiler belongs to another version of the server";

pub fn compiler_program() -> std::io::Result<PathBuf> {
    acloud_sandbox::child_program(CHILD_BINARY)
}

pub(super) async fn compile(
    program: &Path,
    package: &[u8],
    engine: Hash,
    timeout: Duration,
) -> Ended {
    let budget = Budget {
        timeout,
        max_output_bytes: MAX_CODE_BYTES,
    };
    match helper::run(program, Vec::new(), package, &budget).await {
        Ended::Done(mut answered) => {
            if !answered.starts_with(engine.as_bytes()) {
                return Ended::Unable(OTHER_ENGINE.to_owned());
            }
            answered.drain(..OUT_LEN);
            Ended::Done(answered)
        }
        ended => ended,
    }
}

pub fn compile_package(limits: &Limits) -> Result<Vec<u8>, Failure> {
    let refuse = |code, message: String| Failure { code, message };
    let package = acloud_sandbox::read_limited(limits.max_component_bytes as u64)
        .map_err(|error| refuse("io", error.to_string()))?
        .ok_or_else(|| refuse(TOO_LARGE, "the package is too large".to_owned()))?;
    let engine =
        engine::compiler(limits).map_err(|error| refuse("engine", format!("{error:#}")))?;
    let code = engine
        .precompile_component(&package)
        .map_err(|error| refuse(INVALID, format!("{error:#}")))?;
    Ok([identity(&engine).as_bytes().as_slice(), &code].concat())
}
