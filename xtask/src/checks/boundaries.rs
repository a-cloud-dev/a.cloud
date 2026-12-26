use super::manifests::{self, Row};
use super::tables::SQL_OWNERS;
use crate::error::Result;
use crate::lex::{self, Token, matching_close};
use crate::repo::{Repo, is_vendored, line_of};
use crate::report::{Findings, Violation};
use std::collections::BTreeMap;

const SQL_FIX: &str = "move the query into the crate that owns the table as a function and call that function; SQL lives only in crates/base, crates/files, crates/store and crates/core.";
const SQL_VERBS: &[&str] = &[
    "SELECT ",
    "INSERT INTO ",
    "UPDATE ",
    "DELETE FROM ",
    "CREATE TABLE ",
    "ALTER TABLE ",
    "DROP TABLE ",
];
const BEFORE_A_ROOT_PATH: &[&str] = &[
    "as", "break", "dyn", "else", "for", "if", "impl", "in", "match", "mut", "pub", "return",
    "use", "where",
];
const RAW_SQL_NAMES: &[&str] = &["raw_sql", "QueryBuilder"];

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    let Some(rows) = manifests::read_table(repo)? else {
        findings.skip("AGENTS.md does not exist or has no dependency table");
        return Ok(findings);
    };
    let workspace = manifests::workspace_paths(repo)?;
    let mut idents = BTreeMap::new();
    for row in &rows {
        if let Some((_, manifest)) = manifests::parse(repo, &row.dir)?
            && let Some(name) = manifests::package_name(&manifest)
        {
            idents.insert(row.dir.clone(), name.replace('-', "_"));
        }
    }
    for row in &rows {
        check_manifest(repo, row, &rows, &workspace, &mut findings)?;
        check_sources(repo, row, &rows, &idents, &mut findings)?;
    }
    check_unlisted(repo, &rows, &mut findings)?;
    Ok(findings)
}

fn check_manifest(
    repo: &Repo,
    row: &Row,
    rows: &[Row],
    workspace: &BTreeMap<String, String>,
    findings: &mut Findings,
) -> Result<()> {
    let Some((text, manifest)) = manifests::parse(repo, &row.dir)? else {
        if expects_manifest(&row.dir) {
            findings.skip(format!("{}/ has no Cargo.toml yet", row.dir));
        }
        return Ok(());
    };
    findings.scanned += 1;
    let rel = format!("{}/Cargo.toml", row.dir);
    for dep in manifests::dependencies(&text, &manifest, &row.dir, workspace) {
        let Some(target) = dep.target_dir else {
            continue;
        };
        if target == row.dir || row.allowed.contains(&target) {
            continue;
        }
        let known = rows.iter().any(|r| r.dir == target);
        findings.push(Violation::new(
            &rel,
            dep.line,
            forbidden(&row.dir, &dep.name, &target, known),
            dependency_fix(row),
        ));
    }
    Ok(())
}

fn expects_manifest(dir: &str) -> bool {
    dir.starts_with("crates/") || dir == "server" || dir == "xtask"
}

fn forbidden(dir: &str, name: &str, target: &str, known: bool) -> String {
    if known {
        format!("{dir} depends on `{name}` ({target}), which the AGENTS.md table does not allow")
    } else {
        format!("{dir} depends on `{name}` at {target}, which is not in the AGENTS.md table")
    }
}

fn dependency_fix(row: &Row) -> String {
    let allowed = if row.allowed.is_empty() {
        "nothing of ours".to_owned()
    } else {
        row.allowed.join(", ")
    };
    format!(
        "remove the dependency and move the shared code into an allowed crate ({allowed}); types shared with web belong in crates/api, domain logic in crates/core. Change the AGENTS.md table only as a deliberate architecture decision."
    )
}

fn check_sources(
    repo: &Repo,
    row: &Row,
    rows: &[Row],
    idents: &BTreeMap<String, String>,
    findings: &mut Findings,
) -> Result<()> {
    let forbidden: Vec<(&String, &String)> = idents
        .iter()
        .filter(|(dir, _)| **dir != row.dir && !row.allowed.contains(dir))
        .collect();
    if rows.iter().all(|r| r.dir != row.dir) {
        return Ok(());
    }
    for file in repo.files(&row.dir, &["rs"])? {
        findings.scanned += 1;
        let tokens = match lex::tokens(&file.text) {
            Ok(tokens) => tokens,
            Err(message) => {
                findings.push(Violation::new(
                    &file.rel,
                    1,
                    format!("cannot lex: {message}"),
                    "fix the syntax error first",
                ));
                continue;
            }
        };
        for (index, token) in tokens.iter().enumerate() {
            if let Some((dir, _)) = forbidden.iter().find(|(_, ident)| token.is_ident(ident))
                && !is_nested_segment(&tokens, index)
            {
                findings.push(Violation::new(
                    &file.rel,
                    line_of(&file.text, token.start),
                    format!(
                        "{} uses crate `{}` from {dir}, which the AGENTS.md table does not allow",
                        row.dir,
                        token.ident().unwrap_or("")
                    ),
                    dependency_fix(row),
                ));
            }
        }
        if !SQL_OWNERS.contains(&row.dir.as_str()) {
            check_sql(&file.rel, &file.text, &tokens, findings);
        }
    }
    Ok(())
}

fn is_nested_segment(tokens: &[Token], index: usize) -> bool {
    index >= 3
        && tokens[index - 1].is_punct(':')
        && tokens[index - 2].is_punct(':')
        && tokens[index - 3]
            .ident()
            .is_some_and(|name| !BEFORE_A_ROOT_PATH.contains(&name))
}

fn check_sql(rel: &str, text: &str, tokens: &[Token], findings: &mut Findings) {
    for (index, token) in tokens.iter().enumerate() {
        if let Some(name) = sqlx_query_use(tokens, index) {
            findings.push(Violation::new(
                rel,
                line_of(text, token.start),
                format!("`sqlx::{name}` outside the crates that own tables"),
                SQL_FIX,
            ));
        }
        if let Some(literal) = token.string_value()
            && SQL_VERBS.iter().any(|verb| {
                literal.trim_start().starts_with(verb) && literal.trim().len() > verb.len()
            })
        {
            findings.push(Violation::new(
                rel,
                line_of(text, token.start),
                "SQL statement in a string literal outside the crates that own tables",
                SQL_FIX,
            ));
        }
    }
}

fn sqlx_query_use(tokens: &[Token], index: usize) -> Option<String> {
    if !tokens[index].is_ident("sqlx") {
        return None;
    }
    let colons = tokens.get(index + 1)?.is_punct(':') && tokens.get(index + 2)?.is_punct(':');
    if !colons {
        return None;
    }
    let next = tokens.get(index + 3)?;
    if let Some(name) = next.ident() {
        return is_query_name(name).then(|| name.to_owned());
    }
    if next.is_open('{') {
        let close = matching_close(tokens, index + 3)?;
        return tokens[index + 3..close]
            .iter()
            .filter_map(Token::ident)
            .find(|name| is_query_name(name))
            .map(str::to_owned);
    }
    None
}

fn is_query_name(name: &str) -> bool {
    name.starts_with("query") || RAW_SQL_NAMES.contains(&name)
}

fn check_unlisted(repo: &Repo, rows: &[Row], findings: &mut Findings) -> Result<()> {
    for manifest in repo.list("", &["toml"])? {
        let Some(dir) = manifest.strip_suffix("/Cargo.toml") else {
            continue;
        };
        if !dir.is_empty() && !is_vendored(&manifest) && rows.iter().all(|r| r.dir != dir) {
            findings.push(Violation::new(
                &manifest,
                1,
                format!("crate directory {dir} is not in the AGENTS.md table, so its dependencies are unchecked"),
                "add a row for it to the AGENTS.md table with the crates it may depend on, or remove the crate.",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    const TABLE: &str = "| Path | Owns | May depend on |\n| --- | --- | --- |\n| `crates/core` | x | nothing of ours |\n| `crates/api` | x | nothing of ours |\n| `crates/dav` | x | `core` |\n| `server` | x | `core`, `api`, `dav` |\n";
    const ROOT: &str = "[workspace]\nmembers = [\"crates/*\"]\n[workspace.dependencies]\nacloud-core = { path = \"crates/core\" }\nacloud-api = { path = \"crates/api\" }\nacloud-dav = { path = \"crates/dav\" }\n";

    fn package(name: &str, deps: &str) -> String {
        format!("[package]\nname = \"{name}\"\n[dependencies]\n{deps}")
    }

    fn base() -> Vec<(&'static str, String)> {
        vec![
            ("AGENTS.md", TABLE.to_owned()),
            ("Cargo.toml", ROOT.to_owned()),
            ("crates/core/Cargo.toml", package("acloud-core", "")),
            ("crates/api/Cargo.toml", package("acloud-api", "")),
            (
                "crates/dav/Cargo.toml",
                package("acloud-dav", "acloud-core.workspace = true\n"),
            ),
            (
                "server/Cargo.toml",
                package(
                    "acloud",
                    "acloud-core.workspace = true\nacloud-dav.workspace = true\n",
                ),
            ),
        ]
    }

    fn run_with(extra: &[(&str, &str)]) -> Findings {
        let base = base();
        let mut files: Vec<(&str, &str)> = base.iter().map(|(p, c)| (*p, c.as_str())).collect();
        files.retain(|(p, _)| !extra.iter().any(|(e, _)| e == p));
        files.extend_from_slice(extra);
        let dir = fixture(&files);
        run(&Repo::new(dir.path())).unwrap()
    }

    #[test]
    fn allowed_dependencies_pass() {
        let findings = run_with(&[(
            "server/src/main.rs",
            "use acloud_core::x;\nuse acloud_dav::y;\n",
        )]);
        assert!(!findings.failed(), "{:?}", findings.violations);
    }

    #[test]
    fn manifest_dependency_outside_the_table_fails_with_line() {
        let manifest = package(
            "acloud-dav",
            "acloud-core.workspace = true\nacloud-api.workspace = true\n",
        );
        let findings = run_with(&[("crates/dav/Cargo.toml", &manifest)]);
        assert_eq!(findings.violations.len(), 1);
        assert_eq!(findings.violations[0].file, "crates/dav/Cargo.toml");
        assert_eq!(findings.violations[0].line, 5);
    }

    #[test]
    fn a_vendored_crate_is_allowed_once_the_table_names_it() {
        let manifest = package(
            "xtask",
            "acloud-licences = { path = \"../vendor/acloud-licences\" }\n",
        );
        let licences = package("acloud-licences", "");
        let table = |allowed: &str| {
            format!(
                "{TABLE}| `vendor/acloud-licences` | x | nothing of ours |\n| `xtask` | x | {allowed} |\n"
            )
        };
        let run = |allowed: &str| {
            run_with(&[
                ("AGENTS.md", &table(allowed)),
                ("vendor/acloud-licences/Cargo.toml", &licences),
                ("xtask/Cargo.toml", &manifest),
            ])
        };
        assert_eq!(run("nothing of ours").violations.len(), 1);
        let allowed = run("`acloud-licences`");
        assert!(!allowed.failed(), "{:?}", allowed.violations);
    }

    #[test]
    fn use_path_outside_the_table_fails() {
        let findings = run_with(&[("crates/core/src/lib.rs", "\nuse acloud_dav::x;\n")]);
        assert_eq!(findings.violations.len(), 1);
        assert_eq!(findings.violations[0].line, 2);
    }

    #[test]
    fn a_nested_module_with_a_crate_name_passes_but_the_crate_root_does_not() {
        let nested = run_with(&[("crates/core/src/lib.rs", "use exports::acloud_dav::x;\n")]);
        assert!(!nested.failed(), "{:?}", nested.violations);
        let rooted = run_with(&[("crates/core/src/lib.rs", "use ::acloud_dav::x;\n")]);
        assert_eq!(rooted.violations.len(), 1);
    }

    #[test]
    fn sqlx_queries_outside_core_fail_but_inside_core_pass() {
        let code = "fn f() { sqlx::query(\"x\"); }\nuse sqlx::{PgPool, query_as};\nfn g() { let s = \"SELECT id FROM t\"; }\n";
        let outside = run_with(&[("crates/dav/src/lib.rs", code)]);
        assert_eq!(outside.violations.len(), 3);
        let inside = run_with(&[("crates/core/src/lib.rs", code)]);
        assert!(!inside.failed());
    }

    #[test]
    fn unlisted_crate_directories_fail() {
        let findings = run_with(&[("crates/extra/Cargo.toml", "[package]\nname = \"extra\"\n")]);
        assert!(
            findings
                .violations
                .iter()
                .any(|v| v.file == "crates/extra/Cargo.toml")
        );
    }

    #[test]
    fn missing_agents_md_is_skipped() {
        let dir = fixture(&[]);
        let findings = run(&Repo::new(dir.path())).unwrap();
        assert_eq!(findings.skipped.len(), 1);
    }
}
