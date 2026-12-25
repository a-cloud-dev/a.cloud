#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;
use serde::Deserialize;

use super::history;
use crate::error::{Error, Result};
use crate::repo::{Repo, SourceFile, line_of};
use crate::report::{Findings, Violation};

const LIST: &str = "docs/web-hooks.toml";
const ROOT: &str = "server/resources/js";
const HOOKS: &str = "server/resources/js/ui/hooks/";
const STORE: &str = "server/resources/js/ui/store.ts";
const USERS: usize = 2;

const SINGLE_FIX: &str = "put the hook beside the component that uses it; an effect that only runs on a change is a plain `useEffect` there.";
const NAME_FIX: &str = "join the two hooks, or name each after what it does.";
const LISTENERS_FIX: &str =
    "keep the value in `createStore` from ui/store.ts and read it with `useStore`.";
const LIST_FIX: &str = "the list holds what was there when the rule came and only gets shorter.";

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Exceptions {
    single_use: BTreeMap<String, String>,
    same_name: BTreeMap<String, String>,
    own_listeners: BTreeMap<String, String>,
}

struct Found {
    file: String,
    line: usize,
    problem: String,
    fix: &'static str,
}

type Cases = BTreeMap<String, Vec<Found>>;

struct Hook<'a> {
    name: &'a str,
    file: &'a str,
    line: usize,
}

struct Import<'a> {
    names: BTreeSet<&'a str>,
    module: &'a str,
}

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    let mut files = repo.files(ROOT, &["ts", "tsx"])?;
    files.retain(|file| !is_test(&file.rel));
    findings.scanned = files.len();
    let listed = parse(&repo.read(LIST)?.unwrap_or_default())?;
    let hooks = exported_hooks(&files)?;
    report(
        &single_use(&files, &hooks)?,
        &listed.single_use,
        &mut findings,
    );
    report(&same_name(&hooks), &listed.same_name, &mut findings);
    report(
        &own_listeners(&files)?,
        &listed.own_listeners,
        &mut findings,
    );
    only_shorter(repo, &listed, &mut findings)?;
    Ok(findings)
}

fn parse(text: &str) -> Result<Exceptions> {
    toml::from_str(text).map_err(|error| Error::new(format!("{LIST}: {error}")))
}

fn pattern(source: &str) -> Result<Regex> {
    Regex::new(source).map_err(|error| Error::new(error.to_string()))
}

fn is_test(rel: &str) -> bool {
    rel.contains(".test.") || rel.ends_with(".dom.tsx")
}

fn exported_hooks(files: &[SourceFile]) -> Result<Vec<Hook<'_>>> {
    let export = pattern(r"(?m)^export (?:function|const) (use[A-Z]\w*)")?;
    let mut hooks = Vec::new();
    for file in files {
        for found in export.captures_iter(&file.text) {
            let (_, [name]) = found.extract();
            hooks.push(Hook {
                name,
                file: &file.rel,
                line: line_of(&file.text, found.get_match().start()),
            });
        }
    }
    Ok(hooks)
}

fn imports(files: &[SourceFile]) -> Result<Vec<Vec<Import<'_>>>> {
    let from = pattern(r"(?:import|export)\s+(?:type\s+)?\{([^}]*)\}\s+from\s+'([^']+)'")?;
    let word = pattern(r"\w+")?;
    let in_file = |file| {
        let text: &str = file;
        from.captures_iter(text)
            .map(|found| {
                let (_, [names, module]) = found.extract();
                Import {
                    names: word.find_iter(names).map(|name| name.as_str()).collect(),
                    module,
                }
            })
            .collect()
    };
    Ok(files.iter().map(|file| in_file(&file.text)).collect())
}

fn single_use(files: &[SourceFile], hooks: &[Hook]) -> Result<Cases> {
    let imports = imports(files)?;
    let mut cases = Cases::new();
    for hook in hooks {
        let Some(stem) = hook.file.strip_prefix(HOOKS) else {
            continue;
        };
        let stem = stem.trim_end_matches(".tsx").trim_end_matches(".ts");
        let uses = |import: &Import| {
            import.names.contains(hook.name)
                && import.module.trim_end_matches(".ts").rsplit('/').next() == Some(stem)
        };
        let users = imports.iter().filter(|file| file.iter().any(uses)).count();
        if users < USERS {
            cases.entry(hook.name.to_owned()).or_default().push(Found {
                file: hook.file.to_owned(),
                line: hook.line,
                problem: format!(
                    "`{}` is a shared hook with {users} using file(s), {USERS} are needed",
                    hook.name
                ),
                fix: SINGLE_FIX,
            });
        }
    }
    Ok(cases)
}

fn same_name(hooks: &[Hook]) -> Cases {
    let mut named: BTreeMap<&str, Vec<&Hook>> = BTreeMap::new();
    for hook in hooks {
        named.entry(hook.name).or_default().push(hook);
    }
    let twice = named.into_iter().filter(|(_, hooks)| hooks.len() > 1);
    let found = |hook: &Hook, first: &str| Found {
        file: hook.file.to_owned(),
        line: hook.line,
        problem: format!("`{}` is also exported by {first}", hook.name),
        fix: NAME_FIX,
    };
    twice
        .map(|(name, hooks)| {
            let others = hooks.iter().skip(1);
            let others = others.map(|hook| found(hook, hooks[0].file)).collect();
            (name.to_owned(), others)
        })
        .collect()
}

fn own_listeners(files: &[SourceFile]) -> Result<Cases> {
    let set = pattern(r"new\s+Set<\(\)\s*=>\s*void>")?;
    let mut cases = Cases::new();
    for file in files.iter().filter(|file| file.rel != STORE) {
        if let Some(first) = set.find(&file.text) {
            let found = Found {
                file: file.rel.clone(),
                line: line_of(&file.text, first.start()),
                problem: "keeps a set of listeners by hand".to_owned(),
                fix: LISTENERS_FIX,
            };
            cases.insert(file.rel.clone(), vec![found]);
        }
    }
    Ok(cases)
}

fn report(cases: &Cases, listed: &BTreeMap<String, String>, findings: &mut Findings) {
    let unlisted = cases.iter().filter(|(name, _)| !listed.contains_key(*name));
    for found in unlisted.flat_map(|(_, found)| found) {
        findings.push(Violation::new(
            &found.file,
            found.line,
            &found.problem,
            found.fix,
        ));
    }
    for (name, reason) in listed {
        if !cases.contains_key(name) {
            let problem = format!("`{name}` is in order now: take it off the list");
            findings.push(Violation::new(LIST, 1, problem, LIST_FIX));
        } else if reason.trim().is_empty() {
            let problem = format!("`{name}` has no reason");
            findings.push(Violation::new(LIST, 1, problem, LIST_FIX));
        }
    }
}

fn only_shorter(repo: &Repo, listed: &Exceptions, findings: &mut Findings) -> Result<()> {
    let Some(revisions) = history::earlier(repo) else {
        findings.skip("no git here: cannot see whether the list grew");
        return Ok(());
    };
    let mut added = BTreeSet::new();
    for revision in revisions {
        let Some(text) = history::text_at(repo, &revision, LIST) else {
            continue;
        };
        let before = parse(&text)?;
        for (now, before) in [
            (&listed.single_use, &before.single_use),
            (&listed.same_name, &before.same_name),
            (&listed.own_listeners, &before.own_listeners),
        ] {
            added.extend(now.keys().filter(|name| !before.contains_key(*name)));
        }
    }
    for name in added {
        let problem = format!("`{name}` was added to the list");
        findings.push(Violation::new(LIST, 1, problem, LIST_FIX));
    }
    Ok(())
}
