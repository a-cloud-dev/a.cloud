use std::io::Write;
use std::process::ExitCode;

use acloud_render::{Kind, render_stream};
use acloud_sandbox::{Limits, enter};

const SANDBOX: Limits = Limits {
    cpu_seconds: 12,
    address_space_bytes: 1024 * 1024 * 1024,
};
const MAX_SIZE: u32 = 2048;

fn main() -> ExitCode {
    match enter(SANDBOX) {
        Ok(Some(notice)) => {
            let _ = writeln!(std::io::stderr(), "{notice}");
        }
        Ok(None) => {}
        Err(refusal) => return fail(&refusal),
    }
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [kind, size] = arguments.as_slice() else {
        return fail("usage: acloud-render <pdf|text|picture|original> <size> < input");
    };
    let (Some(kind), Ok(size)) = (Kind::from_argument(kind), size.parse::<u32>()) else {
        return fail("unknown kind or size");
    };
    if size == 0 || size > MAX_SIZE {
        return fail("size out of range");
    }
    match render_stream(kind, std::io::stdin().lock(), size) {
        Ok(image) => match std::io::stdout().write_all(&image) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => fail(&error.to_string()),
        },
        Err(error) => fail(&error.to_string()),
    }
}

fn fail(message: &str) -> ExitCode {
    let _ = writeln!(std::io::stderr(), "{message}");
    ExitCode::from(2)
}
