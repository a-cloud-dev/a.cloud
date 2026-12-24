use std::collections::{BTreeMap, BTreeSet};

use super::base::Base;
use super::rules::{self, LIST, Rules};
use super::{Counted, WHERE};
use crate::repo::Repo;
use crate::report::{Findings, Violation};

pub fn compare(
    repo: &Repo,
    rules: &Rules,
    counted: &Counted,
    bases: &[Base],
    findings: &mut Findings,
) {
    let mut problems = BTreeSet::new();
    for base in bases {
        problems.extend(thawed(rules, base));
        let left: Vec<&str> = base
            .rules
            .fields
            .keys()
            .map(String::as_str)
            .filter(|name| !rules.fields.contains_key(*name))
            .collect();
        if left.is_empty() {
            problems.extend(raised(rules, base));
        } else {
            problems.extend(handed_on(repo, rules, counted, base, &left));
        }
    }
    for problem in problems {
        findings.push(Violation::new(LIST, 1, problem, WHERE));
    }
}

fn thawed(rules: &Rules, base: &Base) -> Option<String> {
    let known = &base.rules.migrations.frozen;
    if known.is_empty() {
        return None;
    }
    let frozen = &rules.migrations.frozen;
    let added = frozen.iter().find(|one| !known.contains(one))?;
    Some(format!(
        "`{added}` was added to the frozen migrations (compared with {})",
        base.name
    ))
}

fn raised(rules: &Rules, base: &Base) -> Vec<String> {
    let before = &base.rules.fields;
    let grown = |(name, now): (&String, &rules::Field)| {
        let from = before.get(name)?.lines;
        (now.lines > from).then(|| {
            format!(
                "`lines` of {name} went up from {from} to {} (compared with {})",
                now.lines, base.name
            )
        })
    };
    rules.fields.iter().filter_map(grown).collect()
}

fn handed_on(
    repo: &Repo,
    rules: &Rules,
    counted: &Counted,
    base: &Base,
    left: &[&str],
) -> Vec<String> {
    let rev = &base.name;
    let earlier: BTreeSet<&str> = base
        .files
        .iter()
        .map(String::as_str)
        .filter(|rel| {
            let field = base.rules.field_of(rel);
            field.is_some_and(|field| left.contains(&field))
        })
        .collect();
    let mut problems: Vec<String> = earlier
        .iter()
        .filter(|rel| repo.file_exists(rel) && rules::is_counted(rel))
        .filter(|rel| rules.field_of(rel).is_none())
        .map(|rel| format!("`{rel}` stays without a field although its field left the list (compared with {rev})"))
        .collect();
    let handed: BTreeSet<&str> = base
        .moved
        .iter()
        .filter(|(from, _)| earlier.contains(from.as_str()))
        .map(|(_, to)| to.as_str())
        .chain(earlier.iter().copied())
        .collect();
    for (name, files) in counted {
        problems.extend(risen(name, files, &handed, base));
    }
    let total = |rules: &Rules| {
        rules
            .fields
            .values()
            .map(|field| field.lines)
            .sum::<usize>()
    };
    let (before, now) = (total(&base.rules), total(rules));
    if now >= before {
        problems.push(format!(
            "{} left the list, but all fields together went from {before} to {now} lines (compared with {rev})",
            left.join(", ")
        ));
    }
    problems
}

fn risen(
    name: &str,
    files: &BTreeMap<String, usize>,
    handed: &BTreeSet<&str>,
    base: &Base,
) -> Option<String> {
    let before = base.rules.fields.get(name).map_or(0, |field| field.lines);
    let own = files
        .iter()
        .filter(|(rel, _)| !handed.contains(rel.as_str()));
    let now: usize = own.map(|(_, lines)| lines).sum();
    (now > before).then(|| {
        format!(
            "{name} went up from {before} to {now} lines in files that do not come from the field that left (compared with {})",
            base.name
        )
    })
}
