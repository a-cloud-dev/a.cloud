use crate::ci::env::Env;
use crate::ci::host::Host;
use crate::ci::part::{self, Shard};
use crate::ci::plan::{SELF, Step};
use crate::ci::schedule::{Outcome, Status};
use crate::ci::{checks, tools};
use crate::error::{Error, Result};
use std::fs::File;
use std::io::Write;
use std::process::Stdio;
use std::time::Instant;

pub const LOG_DIR: &str = "target/ci";

pub fn log_path(name: &str) -> String {
    format!("{LOG_DIR}/{}.log", name.replace(' ', "-"))
}

fn skip_reason(env: &Env, host: Host, step: &Step) -> Option<String> {
    if let Some(reason) = host.unavailable(step) {
        return Some(reason.to_owned());
    }
    if let Some(file) = step.file.filter(|file| !env.root.join(file).is_file()) {
        return Some(format!("{file} does not exist"));
    }
    if step.name == "pr title" && env.get(checks::TITLE_VARIABLE).is_none() {
        return Some("no --title given".to_owned());
    }
    None
}

fn spawn(env: &Env, host: Host, step: &Step, shard: Option<Shard>, log: &mut File) -> Result<bool> {
    if let Some(problem) = tools::missing(env, step.tools) {
        writeln!(log, "{problem}")?;
        return Err(Error::new(problem));
    }
    let program = if step.program == SELF {
        std::env::current_exe()?.to_string_lossy().into_owned()
    } else {
        step.program.to_owned()
    };
    let root = env.root.to_string_lossy();
    let mut command = env.command(&program);
    command.args(step.args.iter().map(|arg| arg.replace("{root}", &root)));
    if step.program == SELF {
        command.arg("--root").arg(&env.root);
    }
    let part::Extra { options, filters } = part::extra(env, step, shard, log)?;
    let filters: Vec<String> = filters
        .into_iter()
        .chain(host.test_filters(step).into_iter().map(str::to_owned))
        .collect();
    command.args(&options);
    if !filters.is_empty() {
        command.arg("--").args(&filters);
    }
    writeln!(
        log,
        "$ {} {} {} {}",
        step.program,
        step.args.join(" "),
        options.join(" "),
        filters.join(" ")
    )?;
    let opt_out = host.opt_out(step);
    if let Some((name, value)) = opt_out {
        writeln!(
            log,
            "{name}={value}: no Landlock here, children run unconfined"
        )?;
    }
    let status = command
        .envs(step.env.iter().copied())
        .envs(opt_out)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log.try_clone()?)
        .status()
        .map_err(|e| Error::new(format!("could not start `{}`: {e}", step.program)))?;
    Ok(status.success())
}

pub fn execute(env: &Env, host: Host, step: &Step, shard: Option<Shard>) -> Outcome {
    if let Some(reason) = skip_reason(env, host, step) {
        return Outcome::without_run(step.name, Status::NotCovered, reason);
    }
    let relative = log_path(step.name);
    let started = Instant::now();
    let result = File::create(env.root.join(&relative))
        .map_err(Error::from)
        .and_then(|mut log| spawn(env, host, step, shard, &mut log));
    let (status, detail) = match result {
        Ok(true) => (Status::Passed, None),
        Ok(false) => (Status::Failed, None),
        Err(error) => (Status::Failed, Some(error.to_string())),
    };
    Outcome {
        name: step.name.to_owned(),
        status,
        seconds: started.elapsed().as_secs_f32(),
        log: Some(relative),
        detail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ci::plan::STEP;
    use crate::ci::tools::Tool;
    use crate::testkit::fixture;

    fn run(step: &Step) -> (tempfile::TempDir, Outcome) {
        let dir = fixture(&[("target/ci/.keep", "")]);
        let env = Env::new(dir.path());
        let outcome = execute(&env, Host::detect(&env), step, None);
        (dir, outcome)
    }

    #[test]
    fn a_step_reports_success_and_failure_and_writes_its_log() {
        let good = Step {
            name: "good step",
            program: "echo",
            args: &["{root}"],
            ..STEP
        };
        let (dir, outcome) = run(&good);
        assert_eq!(outcome.status, Status::Passed);
        assert_eq!(outcome.log.as_deref(), Some("target/ci/good-step.log"));
        let log = std::fs::read_to_string(dir.path().join("target/ci/good-step.log")).unwrap();
        assert!(log.contains(&dir.path().to_string_lossy().into_owned()));
        let bad = Step {
            name: "bad",
            program: "false",
            ..STEP
        };
        assert_eq!(run(&bad).1.status, Status::Failed);
    }

    #[test]
    fn a_missing_tool_fails_the_step_instead_of_skipping_it() {
        let step = Step {
            name: "needs a database",
            program: "true",
            tools: &[Tool::Database],
            ..STEP
        };
        let dir = fixture(&[("target/ci/.keep", "")]);
        let mut env = Env::new(dir.path());
        env.set("DATABASE_URL", "postgres://a@127.0.0.1:1/a");
        let outcome = execute(&env, Host::detect(&env), &step, None);
        assert_eq!(outcome.status, Status::Failed);
        assert!(
            outcome
                .detail
                .unwrap()
                .contains("brew install postgresql@17")
        );
    }

    #[test]
    fn absent_files_and_linux_only_steps_are_not_covered() {
        let step = Step {
            name: "later",
            program: "true",
            file: Some("server/package.json"),
            ..STEP
        };
        assert_eq!(run(&step).1.status, Status::NotCovered);
        let linux = Step {
            name: "linux",
            program: "true",
            linux_only: true,
            ..STEP
        };
        let expected = if cfg!(target_os = "linux") {
            Status::Passed
        } else {
            Status::NotCovered
        };
        assert_eq!(run(&linux).1.status, expected);
    }
}
