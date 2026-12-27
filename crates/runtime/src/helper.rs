use std::{io::ErrorKind, os::unix::process::ExitStatusExt, path::Path, process::ExitStatus};

use acloud_sandbox::{Budget, Completed, Error, Job};

const ITS_OWN_REFUSAL: i32 = 2;
const ABOUT_THE_APP: [&str; 3] = [REFUSED, INVALID, TOO_LARGE];
const ITS_LIMITS: [i32; 2] = [ABORTED, OUT_OF_PROCESSOR_TIME];
const ABORTED: i32 = 6;
const OUT_OF_PROCESSOR_TIME: i32 = 24;
const OUT_OF_MEMORY: i32 = 9;
const REASON_CHARACTERS: usize = 500;
const NOT_FINISHED: &str = "the app cannot be examined or compiled within the limits of processor time and memory, or it makes the compiler fail";

pub(crate) const NEEDS_MEMORY: &str =
    "preparing the app needs more memory than this server has free";
pub(crate) const DISTURBED: &str = "io";
pub(crate) const REFUSED: &str = "refused";
pub(crate) const INVALID: &str = "invalid";
pub(crate) const TOO_LARGE: &str = "toolarge";

#[derive(Debug)]
pub(crate) enum Ended {
    Done(Vec<u8>),
    Refused(String),
    Unable(String),
    OutOfMemory,
    NotNow,
}

pub(crate) async fn run(
    program: &Path,
    arguments: Vec<String>,
    app: &[u8],
    budget: &Budget,
) -> Ended {
    let job = Job {
        arguments,
        prefix: app.to_vec(),
        input: None,
    };
    match acloud_sandbox::run(program, job, budget).await {
        Ok(done) => judged(done, budget.max_output_bytes),
        Err(error) if is_missing(&error) => Ended::Unable(error.to_string()),
        Err(error) => {
            tracing::warn!(%error, "an app could not be examined or compiled now");
            Ended::NotNow
        }
    }
}

fn is_missing(error: &Error) -> bool {
    matches!(error, Error::Io(error) if error.kind() == ErrorKind::NotFound)
}

fn judged(done: Completed, max_output_bytes: u64) -> Ended {
    if done.stdout.len() as u64 >= max_output_bytes {
        return Ended::Refused(NOT_FINISHED.to_owned());
    }
    match done.status.code() {
        Some(0) => Ended::Done(done.stdout),
        Some(ITS_OWN_REFUSAL) => said(done.status, &String::from_utf8_lossy(&done.stderr)),
        Some(_) => Ended::Refused(NOT_FINISHED.to_owned()),
        None => stopped(done.status),
    }
}

fn stopped(status: ExitStatus) -> Ended {
    if status
        .signal()
        .is_some_and(|signal| ITS_LIMITS.contains(&signal))
    {
        return Ended::Refused(NOT_FINISHED.to_owned());
    }
    tracing::warn!(%status, "the system ended the examination or compilation of an app");
    if status.signal() == Some(OUT_OF_MEMORY) {
        Ended::OutOfMemory
    } else {
        Ended::NotNow
    }
}

fn said(status: ExitStatus, errors: &str) -> Ended {
    match acloud_sandbox::parse_failure(errors) {
        Some((code, reason)) if ABOUT_THE_APP.contains(&code) => Ended::Refused(shortened(reason)),
        Some((DISTURBED, _)) => Ended::NotNow,
        _ => Ended::Unable(shortened(&format!(
            "{status}: {}",
            acloud_sandbox::first_line(errors)
        ))),
    }
}

fn shortened(reason: &str) -> String {
    reason.chars().take(REASON_CHARACTERS).collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[tokio::test]
    async fn time_on_the_clock_is_not_held_against_the_app() {
        let budget = Budget {
            timeout: Duration::from_millis(100),
            max_output_bytes: 1,
        };

        let ended = run(Path::new("/bin/sleep"), vec!["60".to_owned()], b"", &budget).await;

        assert!(matches!(ended, Ended::NotNow), "{ended:?}");
    }

    async fn said_by(script: &str) -> Ended {
        let budget = Budget {
            timeout: Duration::from_secs(20),
            max_output_bytes: 1000,
        };
        let arguments = vec!["-c".to_owned(), script.to_owned()];
        run(Path::new("/bin/sh"), arguments, b"", &budget).await
    }

    #[tokio::test]
    async fn a_flood_of_words_ends_the_helper_and_is_cut_short() {
        let flood = "printf 'invalid: ' >&2; head -c 1000000 /dev/zero | tr '\\0' x >&2; exit 2";

        let ended = said_by(flood).await;

        assert!(
            matches!(&ended, Ended::Refused(reason) if reason.len() == 500),
            "{ended:?}"
        );
    }

    #[tokio::test]
    async fn only_its_own_limits_count_against_the_app() {
        for limit in ["XCPU", "ABRT"] {
            let ended = said_by(&format!("kill -{limit} $$")).await;
            assert!(matches!(ended, Ended::Refused(_)), "{limit}: {ended:?}");
        }
        let ended = said_by("kill -9 $$").await;
        assert!(matches!(ended, Ended::OutOfMemory), "{ended:?}");
        for disturbed in ["kill -TERM $$", "echo 'io: broken pipe' >&2; exit 2"] {
            let ended = said_by(disturbed).await;
            assert!(matches!(ended, Ended::NotNow), "{disturbed}: {ended:?}");
        }
    }
}
