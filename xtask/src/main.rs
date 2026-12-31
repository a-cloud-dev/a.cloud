mod bench;
mod checks;
mod ci;
mod cli;
mod cluster;
mod drift;
mod error;
mod git;
mod lex;
mod licences;
mod repo;
mod report;
mod search_bench;
mod smoke;
mod sources;
#[cfg(test)]
mod testkit;
mod text;
mod verify;

use std::io::{self, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut stdout = io::stdout().lock();
    match cli::dispatch(&args, &mut stdout) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            let _ = writeln!(io::stderr(), "xtask: {error}");
            ExitCode::from(2)
        }
    }
}
