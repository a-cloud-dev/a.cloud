use std::process::ExitCode;

use acloud_runtime::{DESCRIBE, Limits, compile_package, describe_package};

const COMPILING_SECONDS: u64 = 400;
const EXAMINING_SECONDS: u64 = 60;
const ADDRESS_SPACE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

fn main() -> ExitCode {
    let is_description = std::env::args()
        .nth(1)
        .is_some_and(|wanted| wanted == DESCRIBE);
    let limits = acloud_sandbox::Limits {
        cpu_seconds: if is_description {
            EXAMINING_SECONDS
        } else {
            COMPILING_SECONDS
        },
        address_space_bytes: ADDRESS_SPACE_BYTES,
    };
    acloud_sandbox::serve(limits, &[], || {
        let work = if is_description {
            describe_package
        } else {
            compile_package
        };
        work(&Limits::default())
    })
}
