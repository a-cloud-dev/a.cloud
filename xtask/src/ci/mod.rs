pub mod checks;
pub mod container;
pub mod db;
pub mod env;
mod execute;
mod host;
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
use plan::{Group, Step};
use schedule::{Event, Outcome, Status};
use std::io::Write;
use std::path::Path;
use std::time::Instant;

const DEFAULT_JOBS: usize = 3;
const TEX_STEP: &str = "tex live";
const WASM_SIZE_STEP: &str = "wasm size";
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub skip_wasm_size: bool,
    pub skip_engines: bool,
    pub only_engines: bool,
    pub only_editor: bool,
    pub changed: Option<String>,
    pub title: Option<String>,
    pub jobs: Option<String>,
    pub linux: bool,
}

fn scope(options: &Options, selected: Vec<Group>) -> Vec<Group> {
    selected
        .into_iter()
        .filter(|group| {
            if options.only_editor {
                *group == Group::Editor
            } else if options.only_engines {
                *group == Group::Engines
            } else {
                !options.skip_engines || *group == Group::App
            }
        })
        .collect()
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

fn declared(root: &Path, step: &Step) -> bool {
    let Some((manifest, feature)) = step.feature else {
        return true;
    };
    std::fs::read_to_string(root.join(manifest))
        .ok()
        .and_then(|text| toml::from_str::<toml::Table>(&text).ok())
        .is_none_or(|table| {
            table
                .get("features")
                .and_then(|features| features.get(feature))
                .is_some()
        })
}

fn containerised(host: Host, steps: Vec<&'static Step>) -> Vec<&'static Step> {
    if host.container {
        return steps
            .into_iter()
            .filter(|step| plan::runs_in_container(step))
            .collect();
    }
    let needed = steps
        .iter()
        .any(|step| !plan::on_host_beside_container(step));
    let mut kept: Vec<&'static Step> = steps
        .into_iter()
        .filter(|step| plan::on_host_beside_container(step))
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

fn plan_steps(
    root: &Path,
    options: &Options,
    groups: &[Group],
) -> (Vec<&'static Step>, Vec<Outcome>) {
    let split = options.skip_engines || options.only_engines || options.only_editor;
    let leave_out = [
        (WASM_SIZE_STEP, options.skip_wasm_size, "--skip-wasm-size"),
        (
            TEX_STEP,
            split,
            "left to the unsplit run and tex-compiler.yml",
        ),
    ];
    let mut steps = plan::select(groups);
    steps.retain(|step| declared(root, step));
    let mut omitted = Vec::new();
    for (name, wanted, why) in leave_out {
        if wanted && steps.iter().any(|step| step.name == name) {
            steps.retain(|step| step.name != name);
            omitted.push(Outcome::without_run(name, Status::NotCovered, why));
        }
    }
    (steps, omitted)
}

fn run_steps(
    env: &Env,
    host: Host,
    steps: &[&'static Step],
    jobs: usize,
    delegated: bool,
    out: &mut impl Write,
) -> Result<Vec<Outcome>> {
    if delegated {
        let stale = env.root.join(container::REPORT_DIR).join("report.json");
        let _ = std::fs::remove_file(stale);
    }
    let mut outcomes = schedule::run(
        steps,
        jobs,
        &|step| execute::execute(env, host, step),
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
    let mut env = Env::new(root);
    let logs = root.join(execute::LOG_DIR);
    std::fs::create_dir_all(&logs).map_err(|e| Error::io(&logs, &e))?;
    let source = report::Source::read(&env);
    let selection = options
        .changed
        .as_deref()
        .map_or_else(select::all, |base| select::changed(&env, base));
    let host = Host::detect(&env);
    let mut groups = scope(options, selection.groups);
    if options.linux && host.container {
        groups = forwarded_groups(groups, env.get(container::GROUPS_VARIABLE));
    }
    if let Some(title) = &options.title {
        env.set(checks::TITLE_VARIABLE, title);
    }
    let names: Vec<&str> = groups.iter().map(|g| g.name()).collect();
    writeln!(out, "selected: {} ({})", names.join(", "), selection.reason)?;
    let (mut steps, omitted) = plan_steps(root, options, &groups);
    if options.linux {
        steps = containerised(host, steps);
        env.set(container::GROUPS_VARIABLE, &names.join(","));
    }
    let delegated = steps.iter().any(|step| step.name == plan::LINUX_STEP.name);
    prepare_database(&mut env, &steps, out)?;
    let container_source = delegated.then(|| container::snapshot(&env).ok()).flatten();
    let mut outcomes = run_steps(&env, host, &steps, jobs, delegated, out)?;
    outcomes.extend(omitted);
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
    use crate::testkit::fixture;

    fn component_steps(manifest: &str) -> Vec<&'static str> {
        let dir = fixture(&[("server/Cargo.toml", manifest)]);
        let (steps, _) = plan_steps(dir.path(), &Options::default(), &[Group::App]);
        steps
            .iter()
            .map(|step| step.name)
            .filter(|name| name.starts_with("component "))
            .collect()
    }

    #[test]
    fn component_runtime_steps_appear_only_once_the_server_declares_the_feature() {
        assert!(component_steps("[features]\ndefault = []\n").is_empty());
        assert!(component_steps("[package]\nname = \"acloud\"\n").is_empty());
        assert_eq!(
            component_steps("[features]\ncomponent-runtime = []\n"),
            ["component clippy", "component test"]
        );
    }

    fn all_groups() -> Vec<Group> {
        plan::SELECTABLE.to_vec()
    }

    #[test]
    fn scope_flags_narrow_the_selected_groups() {
        let with = |options: Options| scope(&options, all_groups());
        assert_eq!(with(Options::default()), all_groups());
        let skip = Options {
            skip_engines: true,
            ..Options::default()
        };
        assert_eq!(with(skip), [Group::App]);
        let editor = Options {
            only_editor: true,
            ..Options::default()
        };
        assert_eq!(with(editor), [Group::Editor]);
        let engines = Options {
            only_engines: true,
            ..Options::default()
        };
        assert_eq!(with(engines), [Group::Engines]);
    }

    #[test]
    fn steps_left_out_on_request_are_reported_as_not_covered() {
        let options = Options {
            skip_wasm_size: true,
            skip_engines: true,
            ..Options::default()
        };
        let dir = fixture(&[]);
        let (steps, omitted) = plan_steps(dir.path(), &options, &all_groups());
        assert!(
            steps
                .iter()
                .all(|s| s.name != TEX_STEP && s.name != WASM_SIZE_STEP)
        );
        let names: Vec<&str> = omitted.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, [WASM_SIZE_STEP, TEX_STEP]);
        assert!(omitted.iter().all(|o| o.status == Status::NotCovered));
    }

    #[test]
    fn jobs_default_and_reject_nonsense() {
        assert_eq!(job_count(None).unwrap(), DEFAULT_JOBS);
        assert_eq!(job_count(Some("5")).unwrap(), 5);
        assert!(job_count(Some("0")).is_err());
        assert!(job_count(Some("x")).is_err());
    }
}
