mod base;
mod migrations;
mod rules;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use self::base::Base;
use self::migrations::Tables;
use self::rules::{LIST, Rules};
use crate::error::Result;
use crate::repo::Repo;
use crate::report::{Findings, Violation};

const ROOTS: &[&str] = &[
    "crates",
    "server/src",
    "server/config",
    "server/resources/js",
];
const CODE: &[&str] = &["rs", "ts", "tsx", "js", "css", "sql", "wit"];
const WHERE: &str = "application logic belongs in the provider or the plugin of its field, not in a.cloud: see docs/platform-2/service-interface.md.";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    let bases = base::bases(repo)?;
    let Some(text) = repo.read(LIST)? else {
        missing(bases.as_deref(), &mut findings);
        return Ok(findings);
    };
    let rules = Rules::parse(&text)?;
    general(&rules, &mut findings);
    let counted = count(repo, &rules, &mut findings)?;
    allowed(&rules, &counted, &mut findings);
    match bases {
        Some(bases) => ratchet(&rules, &bases, &mut findings),
        None => findings.skip("no git here: cannot see whether a number went up"),
    }
    Ok(findings)
}

fn missing(bases: Option<&[Base]>, findings: &mut Findings) {
    if bases.is_some_and(|found| !found.is_empty()) {
        findings.push(Violation::new(LIST, 1, "the list was removed", WHERE));
    } else {
        findings.skip(format!("{LIST} does not exist yet"));
    }
}

fn general(rules: &Rules, findings: &mut Findings) {
    for path in rules.general.keys() {
        if path.ends_with('/') || path.contains('*') {
            findings.push(Violation::new(
                LIST,
                1,
                format!("`{path}`: a general entry names one file"),
                "name each general file with its reason; folders and patterns belong to a field.",
            ));
        }
    }
}

fn count<'a>(
    repo: &Repo,
    rules: &'a Rules,
    findings: &mut Findings,
) -> Result<BTreeMap<&'a str, usize>> {
    let mut counted = BTreeMap::new();
    let tables = migrations::tables(repo, rules)?;
    for root in ROOTS {
        for rel in repo.list(root, CODE)? {
            if !rules::is_counted(&rel) {
                continue;
            }
            findings.scanned += 1;
            if migrations::is_migration(&rel) {
                migration(repo, rules, &tables, &rel, findings)?;
            } else if let Some(field) = rules.field_of(&rel) {
                let text = repo.read_text_or_skip(&rel)?.unwrap_or_default();
                *counted.entry(field).or_default() += rules::lines_without_tests(&rel, &text);
            } else if let Some(field) = rules::named_field(&rel)
                && !rules.general.contains_key(&rel)
            {
                findings.push(unlisted(&rel, field));
            }
        }
    }
    Ok(counted)
}

fn migration(
    repo: &Repo,
    rules: &Rules,
    tables: &Tables,
    rel: &str,
    findings: &mut Findings,
) -> Result<()> {
    if migrations::is_frozen(rules, rel) || rules.general.contains_key(rel) {
        return Ok(());
    }
    let sql = repo.read(rel)?.unwrap_or_default();
    if let Some(field) = migrations::growth(rules, tables, rel, &sql) {
        let mut violation = unlisted(rel, field);
        violation.fix = format!(
            "{WHERE} A new migration for this field may only drop or hand over: DROP, DELETE, REVOKE, ALTER ... SET SCHEMA, ALTER ... OWNER."
        );
        findings.push(violation);
    }
    Ok(())
}

fn unlisted(rel: &str, field: &str) -> Violation {
    Violation::new(
        rel,
        1,
        format!("`{rel}` names the field {field} and is not in the list"),
        format!(
            "{WHERE} A file that is general and only shares the word gets its own line under [general] in {LIST}, with the reason."
        ),
    )
}

fn allowed(rules: &Rules, counted: &BTreeMap<&str, usize>, findings: &mut Findings) {
    for (name, field) in &rules.fields {
        let found = counted.get(name.as_str()).copied().unwrap_or_default();
        let allowed = field.lines;
        if found > allowed {
            findings.push(Violation::new(
                LIST,
                1,
                format!("{name} has {found} lines, {allowed} are allowed"),
                WHERE,
            ));
        } else if found < allowed {
            findings.push(Violation::new(
                LIST,
                1,
                format!("{name} went down to {found} lines: lower `lines` of {name} to {found}"),
                "a lower number keeps the lines that went away from coming back.",
            ));
        }
    }
}

fn thawed(rules: &Rules, base: &Base) -> Option<String> {
    let known = &base.rules.migrations.frozen;
    if known.is_empty() {
        return None;
    }
    let added = rules
        .migrations
        .frozen
        .iter()
        .find(|one| !known.contains(one))?;
    let rev = &base.name;
    Some(format!(
        "`{added}` was added to the frozen migrations (compared with {rev})"
    ))
}

fn ratchet(rules: &Rules, bases: &[Base], findings: &mut Findings) {
    let mut problems = BTreeMap::new();
    for base in bases {
        if let Some(problem) = thawed(rules, base) {
            problems.entry("migrations").or_insert(problem);
        }
        for (name, before) in &base.rules.fields {
            let (from, rev) = (before.lines, &base.name);
            let problem = match rules.fields.get(name) {
                None => format!("{name} left the list (compared with {rev})"),
                Some(now) if now.lines > from => {
                    format!(
                        "`lines` of {name} went up from {from} to {} (compared with {rev})",
                        now.lines
                    )
                }
                Some(_) => continue,
            };
            problems.entry(name.as_str()).or_insert(problem);
        }
    }
    for problem in problems.into_values() {
        findings.push(Violation::new(LIST, 1, problem, WHERE));
    }
}
