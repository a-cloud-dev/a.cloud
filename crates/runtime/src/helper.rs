use std::path::Path;

use acloud_sandbox::{Budget, Completed, Error, Job};

const ITS_OWN_REFUSAL: i32 = 2;
const ABOUT_THE_APP: [&str; 3] = [REFUSED, INVALID, TOO_LARGE];
const NOT_FINISHED: &str = "the app cannot be examined or compiled within the limits of processor time and memory, or it makes the compiler fail";

pub(crate) const REFUSED: &str = "refused";
pub(crate) const INVALID: &str = "invalid";
pub(crate) const TOO_LARGE: &str = "toolarge";

#[derive(Debug)]
pub(crate) enum Ended {
    Done(Vec<u8>),
    Refused(String),
    Unable(String),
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
        Err(Error::TimedOut) => Ended::NotNow,
        Err(error) => Ended::Unable(error.to_string()),
    }
}

fn judged(done: Completed, max_output_bytes: u64) -> Ended {
    if done.stdout.len() as u64 >= max_output_bytes {
        return Ended::Refused(NOT_FINISHED.to_owned());
    }
    if done.status.success() {
        return Ended::Done(done.stdout);
    }
    if done.status.code() != Some(ITS_OWN_REFUSAL) {
        return Ended::Refused(NOT_FINISHED.to_owned());
    }
    let errors = String::from_utf8_lossy(&done.stderr);
    match acloud_sandbox::parse_failure(&errors) {
        Some((code, reason)) if ABOUT_THE_APP.contains(&code) => Ended::Refused(reason.to_owned()),
        _ => Ended::Unable(format!(
            "{}: {}",
            done.status,
            acloud_sandbox::first_line(&errors)
        )),
    }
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
}
