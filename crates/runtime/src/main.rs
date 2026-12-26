use std::process::ExitCode;

use acloud_runtime::{Limits, compile_package};

const SANDBOX: acloud_sandbox::Limits = acloud_sandbox::Limits {
    cpu_seconds: 280,
    address_space_bytes: 4 * 1024 * 1024 * 1024,
};

fn main() -> ExitCode {
    acloud_sandbox::serve(SANDBOX, &[], || compile_package(&Limits::default()))
}
