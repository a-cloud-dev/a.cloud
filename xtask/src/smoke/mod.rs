pub(crate) mod assets;
mod cleanup;
pub(crate) mod http;
mod raw;
pub(crate) mod steps;
mod steps_dav;

use crate::error::{Error, Result};
use http::Client;
use std::io::Write;
use std::time::Instant;

pub const PAYLOAD_BYTES: usize = 3 * 1024 * 1024;

pub struct Context {
    pub browser: Client,
    pub guest: Client,
    pub sync: Client,
    pub user: String,
    pub password: String,
    pub existing_account: bool,
    pub may_create_admin: bool,
    pub payload: Vec<u8>,
    pub folder_name: String,
    pub root_id: i64,
    pub folder_id: i64,
    pub file_id: i64,
    pub share_token: String,
}

type StepFn = fn(&mut Context) -> Result<()>;

const STEPS: &[(&str, StepFn)] = &[
    ("client handshake status.php", steps::status),
    ("open login page", steps::open_login),
    ("favicon and assets answer", assets::answer),
    ("setup first admin", steps::setup),
    ("log in", steps::login),
    ("create folder", steps::create_folder),
    ("upload file", steps::upload),
    ("range download", steps::range_download),
    ("create app password", steps::app_password),
    ("ocs capabilities and user", steps_dav::ocs),
    ("webdav propfind depth 1", steps_dav::propfind),
    ("chunked webdav upload", steps_dav::chunked_upload),
    ("share link, anonymous download", steps::share_link),
    ("login flow v2", steps_dav::login_flow),
    ("trash and restore", steps::trash_and_restore),
    ("remove what the smoke test made", cleanup::clean_up),
];

impl Context {
    fn new(url: &str, user: Option<&str>, password: Option<&str>) -> Self {
        let unique = unique();
        Self {
            browser: Client::new(url),
            guest: Client::new(url),
            sync: Client::new(url),
            existing_account: user.is_some() && password.is_some(),
            may_create_admin: false,
            user: user.map_or_else(|| format!("smoke-{unique}"), str::to_owned),
            password: password.map_or_else(|| format!("Sm0ke-{unique}-{unique}"), str::to_owned),
            payload: pattern(PAYLOAD_BYTES),
            folder_name: format!("smoke-{unique}"),
            root_id: 0,
            folder_id: 0,
            file_id: 0,
            share_token: String::new(),
        }
    }
}

pub fn unique() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("{:x}{:x}", nanos, std::process::id())
}

pub fn pattern(len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| u8::try_from((i * 31 + i / 251) % 256).unwrap_or(0))
        .collect()
}

pub fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, b| {
        (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

pub fn expect(condition: bool, message: impl FnOnce() -> String) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(Error::new(message()))
    }
}

pub fn run(
    url: &str,
    user: Option<&str>,
    password: Option<&str>,
    may_create_admin: bool,
    out: &mut impl Write,
) -> Result<bool> {
    if user.is_some() != password.is_some() {
        return Err(Error::new("--user and --password go together"));
    }
    if user.is_none() && !may_create_admin {
        return Err(Error::new(
            "pass --user and --password of an existing account; --create-admin is only for an installation that has no people yet",
        ));
    }
    let mut context = Context::new(url, user, password);
    context.may_create_admin = may_create_admin;
    run_steps(STEPS, &mut context, out)
}

fn run_steps(
    steps: &[(&str, StepFn)],
    context: &mut Context,
    out: &mut impl Write,
) -> Result<bool> {
    let started = Instant::now();
    let mut failed = false;
    for (name, step) in steps {
        if failed {
            writeln!(out, "skip {name}")?;
            continue;
        }
        let begun = Instant::now();
        let outcome = step(context);
        let millis = begun.elapsed().as_millis();
        match outcome {
            Ok(()) => writeln!(out, "ok   {name:<34} {millis:>6} ms")?,
            Err(error) => {
                failed = true;
                writeln!(out, "FAIL {name:<34} {millis:>6} ms  {error}")?;
            }
        }
    }
    writeln!(
        out,
        "smoke: {} in {} ms",
        if failed { "FAILED" } else { "passed" },
        started.elapsed().as_millis()
    )?;
    Ok(!failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passing(_: &mut Context) -> Result<()> {
        Ok(())
    }

    fn failing(_: &mut Context) -> Result<()> {
        Err(Error::new("boom"))
    }

    #[test]
    fn one_line_per_step_with_timing_and_later_steps_skipped_after_a_failure() {
        let mut context = Context::new("http://127.0.0.1:1", None, None);
        let steps: [(&str, StepFn); 3] =
            [("first", passing), ("second", failing), ("third", passing)];
        let mut out = Vec::new();
        let passed = run_steps(&steps, &mut context, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(!passed);
        assert!(text.lines().next().unwrap().starts_with("ok   first"));
        assert!(text.contains("FAIL second") && text.contains("boom"));
        assert!(text.contains("skip third"));
        assert!(text.contains("ms"));
    }

    #[test]
    fn payload_pattern_and_checksum_are_deterministic_and_sensitive() {
        let a = pattern(1000);
        assert_eq!(a, pattern(1000));
        let mut b = a.clone();
        b[500] ^= 1;
        assert_ne!(checksum(&a), checksum(&b));
    }

    #[test]
    fn credentials_must_come_as_a_pair() {
        let result = run(
            "http://127.0.0.1:1",
            Some("a"),
            None,
            false,
            &mut Vec::new(),
        );
        assert!(result.is_err());
    }

    #[test]
    fn without_an_account_the_smoke_test_refuses_to_create_one_unless_asked() {
        let result = run("http://127.0.0.1:1", None, None, false, &mut Vec::new());

        assert!(result.is_err_and(|error| error.to_string().contains("--create-admin")));
    }
}
