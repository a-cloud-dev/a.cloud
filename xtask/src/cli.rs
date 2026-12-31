use crate::error::{Error, Result};
use crate::repo::Repo;
use crate::{bench, ci, cluster, drift, licences, search_bench, smoke, verify};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "usage:\n  cargo xtask verify [--rules plugin] [--only <check>] [--strict] [--root <dir>]\n  cargo xtask ci [--changed <ref>] [--title <pr title>] [--jobs <n>] [--linux] [--only <step>,<step>] [--shard <n>/<count>] [--root <dir>]\n  cargo xtask ci-db start|stop|status\n  cargo xtask ci-linux [<command>...]\n  cargo xtask licences\n  cargo xtask site [--sdk <folder>] [--plugins <folder>] [--offline] | --record <folder>\n  cargo xtask pr-title <title>\n  cargo xtask smoke <url> [--user <name> --password <secret> | --create-admin]\n  cargo xtask bench <url> --user <name> --password <secret> [--megabytes 512] [--runs 3]\n  cargo xtask cluster up [--servers 2] [--version <old> --next <new>] | load [--people 400] [--seconds 60] [--work chat|mail|files] | measure growth|limits|quiet|cost|edge | check <name>|all|update | down\n  cargo xtask search-bench [--chunks 100000]\n  cargo xtask nextcloud-drift [--ref <branch|tag>] [--release]";

const SWITCHES: [&str; 4] = ["create-admin", "linux", "release", "strict"];

pub struct Args {
    pub positional: Vec<String>,
    flags: Vec<(String, Option<String>)>,
}

impl Args {
    pub fn parse(raw: &[String], value_flags: &[&str]) -> Result<Self> {
        let mut positional = Vec::new();
        let mut flags = Vec::new();
        let mut iter = raw.iter();
        while let Some(arg) = iter.next() {
            let Some(name) = arg.strip_prefix("--") else {
                positional.push(arg.clone());
                continue;
            };
            if value_flags.contains(&name) {
                let value = iter
                    .next()
                    .ok_or_else(|| Error::new(format!("--{name} needs a value\n{USAGE}")))?;
                flags.push((name.to_owned(), Some(value.clone())));
            } else if SWITCHES.contains(&name) {
                flags.push((name.to_owned(), None));
            } else {
                return Err(Error::new(format!("unknown option `--{name}`\n{USAGE}")));
            }
        }
        Ok(Self { positional, flags })
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.flags
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, v)| v.as_deref())
    }

    pub fn has(&self, name: &str) -> bool {
        self.flags.iter().any(|(n, _)| n == name)
    }
}

fn ci_options(args: &Args) -> ci::Options {
    let owned = |name| args.value(name).map(str::to_owned);
    ci::Options {
        changed: owned("changed"),
        title: owned("title"),
        jobs: owned("jobs"),
        linux: args.has("linux"),
        only: owned("only"),
        shard: owned("shard"),
    }
}

fn cluster_options(args: &Args) -> cluster::Options {
    let owned = |name| args.value(name).map(str::to_owned);
    cluster::Options {
        servers: owned("servers"),
        version: owned("version"),
        next: owned("next"),
        people: owned("people"),
        seconds: owned("seconds"),
        work: owned("work"),
    }
}

fn pr_title(args: &Args, out: &mut impl Write) -> Result<bool> {
    let title = args
        .positional
        .first()
        .cloned()
        .or_else(|| std::env::var(ci::checks::TITLE_VARIABLE).ok())
        .ok_or_else(|| Error::new(format!("pr-title needs a title\n{USAGE}")))?;
    ci::checks::pr_title(&title, out)
}

fn base_url<'a>(args: &'a Args, command: &str) -> Result<&'a str> {
    args.positional
        .first()
        .map(String::as_str)
        .ok_or_else(|| Error::new(format!("{command} needs the base url\n{USAGE}")))
}

fn smoke_command(args: &Args, out: &mut impl Write) -> Result<bool> {
    smoke::run(
        base_url(args, "smoke")?,
        args.value("user"),
        args.value("password"),
        args.has("create-admin"),
        out,
    )
}

fn bench_command(args: &Args, out: &mut impl Write) -> Result<bool> {
    bench::run(
        base_url(args, "bench")?,
        args.value("user"),
        args.value("password"),
        args.value("megabytes"),
        args.value("runs"),
        out,
    )
}

fn root_and_rest(given: &[String]) -> (PathBuf, &[String]) {
    match given {
        [flag, root, rest @ ..] if flag == "--root" => (PathBuf::from(root), rest),
        rest => (default_root(), rest),
    }
}

fn linux_command(rest: &[String]) -> Result<bool> {
    let (root, command) = root_and_rest(rest);
    ci::container::run(&ci::env::Env::new(&root), command)
}

fn site_command(rest: &[String]) -> Result<bool> {
    let (root, rest) = root_and_rest(rest);
    let status = std::process::Command::new("cargo")
        .args([
            "run",
            "--quiet",
            "--locked",
            "--package",
            "acloud-site",
            "--",
        ])
        .args(rest)
        .current_dir(&root)
        .status()
        .map_err(|cause| Error::new(format!("cargo does not start: {cause}")))?;
    if !status.success() || rest.iter().any(|arg| arg == "--record") {
        return Ok(status.success());
    }
    let docs = std::process::Command::new("npm")
        .args(["run", "build"])
        .current_dir(root.join("site/handbook"))
        .env("ASTRO_TELEMETRY_DISABLED", "1")
        .status()
        .map_err(|cause| Error::new(format!("npm does not start: {cause}")))?;
    Ok(docs.success())
}

pub fn dispatch(raw: &[String], out: &mut impl Write) -> Result<bool> {
    let Some((command, rest)) = raw.split_first() else {
        return Err(Error::new(USAGE));
    };
    if command == "ci-linux" {
        return linux_command(rest);
    }
    if command == "site" {
        return site_command(rest);
    }
    let args = Args::parse(
        rest,
        &[
            "rules",
            "only",
            "root",
            "user",
            "password",
            "ref",
            "megabytes",
            "chunks",
            "runs",
            "changed",
            "title",
            "jobs",
            "shard",
            "servers",
            "version",
            "next",
            "people",
            "seconds",
            "work",
        ],
    )?;
    let root = args.value("root").map_or_else(default_root, PathBuf::from);
    match command.as_str() {
        "verify" => {
            let options = verify::Options {
                rules: args.value("rules").map(str::to_owned),
                only: args.value("only").map(str::to_owned),
                strict: args.has("strict"),
            };
            verify::run(&Repo::new(root), &options, out)
        }
        "ci" => ci::run(&root, &ci_options(&args), out),
        "ci-db" => {
            let action = ci::db::parse(args.positional.first().map(String::as_str))?;
            ci::db::run(&ci::env::Env::new(&root), action, out)
        }
        "pr-title" => pr_title(&args, out),
        "licences" => licences::write(&Repo::new(root), out),
        "smoke" => smoke_command(&args, out),
        "bench" => bench_command(&args, out),
        "cluster" => cluster::run(&root, &args.positional, &cluster_options(&args), out),
        "search-bench" => search_bench::run(&root, args.value("chunks"), out),
        "nextcloud-drift" => drift::run(&root, args.value("ref"), args.has("release"), out),
        other => Err(Error::new(format!("unknown command `{other}`\n{USAGE}"))),
    }
}

fn default_root() -> PathBuf {
    std::env::current_dir()
        .ok()
        .and_then(|folder| checkout_around(&folder))
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".."))
}

fn checkout_around(folder: &Path) -> Option<PathBuf> {
    folder
        .ancestors()
        .find(|parent| parent.join("xtask/Cargo.toml").is_file())
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_built_tool_works_on_the_checkout_it_is_started_in() {
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();

        let found = checkout_around(&checkout.join("server/src"));

        assert_eq!(found.as_deref(), Some(checkout));
        assert_eq!(checkout_around(&std::env::temp_dir()), None);
    }

    #[test]
    fn a_root_in_front_is_taken_off_what_is_handed_on() {
        let given = strings(&["--root", "/checkout", "--offline"]);

        let (root, rest) = root_and_rest(&given);

        assert_eq!(root, Path::new("/checkout"));
        assert_eq!(rest, ["--offline"]);
        assert_eq!(root_and_rest(&given[2..]).1, ["--offline"]);
    }

    #[test]
    fn flags_with_values_and_switches_and_positionals_are_separated() {
        let args = Args::parse(
            &strings(&["http://x", "--only", "size", "--strict"]),
            &["only"],
        )
        .unwrap();
        assert_eq!(args.positional, ["http://x"]);
        assert_eq!(args.value("only"), Some("size"));
        assert!(args.has("strict"));
        assert!(args.value("strict").is_none());
    }

    #[test]
    fn a_value_flag_without_value_is_an_error() {
        assert!(Args::parse(&strings(&["--only"]), &["only"]).is_err());
    }

    #[test]
    fn an_unknown_option_starts_nothing_and_prints_usage() {
        let error = dispatch(&strings(&["ci", "--help"]), &mut Vec::new()).unwrap_err();
        assert!(error.to_string().contains("usage:"));
    }

    #[test]
    fn unknown_commands_print_usage() {
        let error = dispatch(&strings(&["nope"]), &mut Vec::new()).unwrap_err();
        assert!(error.to_string().contains("usage:"));
    }
}
