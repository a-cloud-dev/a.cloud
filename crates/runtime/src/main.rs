use std::process::ExitCode;

use acloud_runtime::{DESCRIBE, Limits, compile_package, describe_package};

const SANDBOX: acloud_sandbox::Limits = acloud_sandbox::Limits {
    cpu_seconds: 120,
    address_space_bytes: 4 * 1024 * 1024 * 1024,
};

fn main() -> ExitCode {
    let is_description = std::env::args()
        .nth(1)
        .is_some_and(|wanted| wanted == DESCRIBE);
    acloud_sandbox::serve(SANDBOX, &[], || {
        let work = if is_description {
            describe_package
        } else {
            compile_package
        };
        work(&Limits::default())
    })
}
