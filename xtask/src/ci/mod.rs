pub mod checks;
pub mod container;
pub mod db;
pub mod env;
mod execute;
mod host;
mod part;
mod plan;
mod report;
mod rust_steps;
mod schedule;
mod select;
mod tools;
mod web_steps;

use crate::error::{Error, Result};
use env::Env;
use host::Host;
use part::Shard;
use plan::{Group, Step};
use schedule::{Event, Outcome};
use std::io::Write;
use std::path::Path;
use std::time::Instant;

const DEFAULT_JOBS: usize = 3;
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub changed: Option<String>,
    pub title: Option<String>,
    pub jobs: Option<String>,
    pub linux: bool,
    pub only: Option<String>,
    pub shard: Option<String>,
}

fn job_count(value: Option<&str>) -> Result<usize> {
    let Some(value) = value else {
        return Ok(DEFAULT_JOBS);
    };
    value
        .parse()
        .ok()
        .filter(|jobs| *jobs > 0)
        .ok_or_else(|| Error::new(format!("--jobs needs a positive number, got `{value}`")))
}

fn announce(event: Event<'_>, out: &mut impl Write) -> Result<()> {
    match event {
        Event::Started(step) => writeln!(out, "==> {}", step.name)?,
        Event::Finished(outcome) => writeln!(
            out,
            "{} {} ({:.1}s){}",
            outcome.status.label(),
            outcome.name,
            outcome.seconds,
            outcome
                .log
                .as_deref()
                .map(|log| format!(" {log}"))
                .unwrap_or_default()
        )?,
    }
    out.flush()?;
    Ok(())
}

fn prepare_database(env: &mut Env, steps: &[&Step], out: &mut impl Write) -> Result<()> {
    let wanted = steps
        .iter()
        .any(|step| step.tools.contains(&tools::Tool::Database));
    if !wanted || env.get("DATABASE_URL").is_some() {
        return Ok(());
    }
    match db::start(env) {
        Ok(()) => env.set("DATABASE_URL", db::URL),
        Err(error) => writeln!(out, "private PostgreSQL: {error}")?,
    }
    Ok(())
}

fn containerised(host: Host, steps: Vec<&'static Step>) -> Vec<&'static Step> {
    if host.container {
        return steps
            .into_iter()
            .filter(|step| plan::runs_in_container(step))
            .collect();
    }
    let needed = steps.iter().any(|step| plan::runs_in_container(step));
    let mut kept: Vec<&'static Step> = steps
        .into_iter()
        .filter(|step| !plan::runs_in_container(step))
        .collect();
    if needed {
        kept.push(&plan::LINUX_STEP);
    }
    kept
}

fn forwarded_groups(selected: Vec<Group>, forwarded: Option<String>) -> Vec<Group> {
    let Some(forwarded) = forwarded else {
        return selected;
    };
    selected
        .into_iter()
        .filter(|group| forwarded.split(',').any(|name| name == group.name()))
        .collect()
}

fn run_steps(
    env: &Env,
    host: Host,
    steps: &[&'static Step],
    jobs: usize,
    delegated: bool,
    shard: Option<Shard>,
    out: &mut impl Write,
) -> Result<Vec<Outcome>> {
    if delegated {
        let stale = env.root.join(container::REPORT_DIR).join("report.json");
        let _ = std::fs::remove_file(stale);
    }
    let mut outcomes = schedule::run(
        steps,
        jobs,
        &|step| execute::execute(env, host, step, shard),
        |event| announce(event, out),
    )?;
    if delegated {
        outcomes.extend(report::from_container(env));
    }
    Ok(outcomes)
}

pub fn run(root: &Path, options: &Options, out: &mut impl Write) -> Result<bool> {
    let started = Instant::now();
    let jobs = job_count(options.jobs.as_deref())?;
    let shard = options.shard.as_deref().map(Shard::parse).transpose()?;
    let mut env = Env::new(root);
    let logs = root.join(execute::LOG_DIR);
    std::fs::create_dir_all(&logs).map_err(|e| Error::io(&logs, &e))?;
    let source = report::Source::read(&env);
    let selection = options
        .changed
        .as_deref()
        .map_or_else(select::all, |base| select::changed(&env, base));
    let host = Host::detect(&env);
    let mut groups = selection.groups;
    if options.linux && host.container {
        groups = forwarded_groups(groups, env.get(container::GROUPS_VARIABLE));
    }
    if let Some(title) = &options.title {
        env.set(checks::TITLE_VARIABLE, title);
    }
    let names: Vec<&str> = groups.iter().map(|g| g.name()).collect();
    writeln!(out, "selected: {} ({})", names.join(", "), selection.reason)?;
    let mut steps = part::only(plan::select(&groups), options.only.as_deref(), shard)?;
    if options.linux {
        steps = containerised(host, steps);
        env.set(container::GROUPS_VARIABLE, &names.join(","));
    }
    let delegated = steps.iter().any(|step| step.name == plan::LINUX_STEP.name);
    prepare_database(&mut env, &steps, out)?;
    let container_source = delegated.then(|| container::snapshot(&env).ok()).flatten();
    let mut outcomes = run_steps(&env, host, &steps, jobs, delegated, shard, out)?;
    if !options.linux || host.container {
        outcomes.extend(host.gaps(&groups));
    }
    report::summarize(&outcomes, out)?;
    let passed = report::passed(&outcomes);
    report::write(
        &env,
        &report::Report {
            source: source.combined(report::Source::read(&env)),
            finished_unix: report::now_unix(),
            selection: selection.reason,
            landlock: host.landlock,
            container_source,
            groups: names,
            tools: tools::versions(&env).into_iter().collect(),
            passed,
            seconds: started.elapsed().as_secs_f32(),
            steps: outcomes,
        },
    )?;
    writeln!(out, "report: {}/report.json", execute::LOG_DIR)?;
    Ok(passed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_default_and_reject_nonsense() {
        assert_eq!(job_count(None).unwrap(), DEFAULT_JOBS);
        assert_eq!(job_count(Some("5")).unwrap(), 5);
        assert!(job_count(Some("0")).is_err());
        assert!(job_count(Some("x")).is_err());
    }
}
