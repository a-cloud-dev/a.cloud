use crate::error::Result;
use crate::lex::{self, Token};
use crate::repo::Repo;
use crate::report::Findings;

use super::apps::{functions, writers};

const ROOT: &str = "crates/rights";
const APPS_ONLY: [&str; 7] = [
    "clear_connections",
    "clear_grants",
    "connect",
    "decide_event",
    "disconnect",
    "give",
    "take_back",
];
const MAY_NAME_THEM: [&str; 2] = ["crates/apps/", "crates/rights/"];
const ASKS_WHO: [&str; 4] = ["Administrator", "By", "Ctx", "Call"];
const WITHOUT_BY: [(&str, &str); 9] = [
    (
        "sweep_kept",
        "the hourly clean-up of rights changes no app applied in time: they never took effect",
    ),
    (
        "let_go",
        "the app that is told that a person is gone lets a thing of theirs go, `Left` holds its call",
    ),
    (
        "leave",
        "the app that is told that a person is gone leaves a thing to the administrators, `Left` holds its call",
    ),
    (
        "hold_back",
        "the list of administrators is full, so a thing of a person who is gone waits, `Left` holds the call of its app",
    ),
    (
        "told_again",
        "the hourly clean-up tells an app again of a person who is gone and notes when it did",
    ),
    (
        "answered",
        "an app was done with hearing that a person is gone, so nothing of theirs waits for it any more",
    ),
    (
        "settle",
        "the hourly clean-up after a person who is gone: nobody asks for it, the audit row says why",
    ),
    (
        "hop",
        "it only notes that a call between apps was refused, for the administrator to read",
    ),
    (
        "record",
        "it is the audit row itself, written inside the change of a caller who was already asked",
    ),
];

pub(super) fn judge(repo: &Repo, findings: &mut Findings) -> Result<()> {
    if !repo.dir_exists(ROOT) {
        return Ok(());
    }
    writes_say_who(repo, findings)?;
    only_apps_changes(repo, findings)
}

fn writes_say_who(repo: &Repo, findings: &mut Findings) -> Result<()> {
    let mut read = Vec::new();
    for file in repo.files(&format!("{ROOT}/src"), &["rs"])? {
        findings.scanned += 1;
        let tokens = lex::tokens(&file.text).unwrap_or_default();
        let functions = functions(repo, ROOT, &tokens)?;
        read.push((file, functions));
    }
    let writing = writers(read.iter().flat_map(|(_, functions)| functions));
    for (file, functions) in &read {
        for function in functions.iter().filter(|function| function.is_offered) {
            let says_who = ASKS_WHO.iter().any(|kind| function.takes.contains(*kind));
            let is_excused = WITHOUT_BY.iter().any(|(name, _)| *name == function.name);
            if writing.contains(&function.name) && !says_who && !is_excused {
                findings.at(
                    file,
                    function.start,
                    format!("{} writes without saying who does it", function.name),
                    "take &By, an Administrator, a Ctx or the app's Call, or add it to WITHOUT_BY in xtask with its reason.",
                );
            }
        }
    }
    Ok(())
}

fn only_apps_changes(repo: &Repo, findings: &mut Findings) -> Result<()> {
    let mut files = repo.files("crates", &["rs"])?;
    files.extend(repo.files("server/src", &["rs"])?);
    for file in files {
        let is_judged = (file.rel.starts_with("server/") || file.rel.contains("/src/"))
            && !MAY_NAME_THEM.iter().any(|own| file.rel.starts_with(own));
        if !is_judged {
            continue;
        }
        let tokens = lex::tokens(&file.text).unwrap_or_default();
        for found in named_from_rights(&tokens) {
            if APPS_ONLY.contains(&found.0) {
                findings.at(
                    &file,
                    found.1,
                    format!("{} is called past apps::permit", found.0),
                    "change grants and connections through acloud_apps, which counts the revision.",
                );
            }
        }
    }
    Ok(())
}

fn named_from_rights(tokens: &[Token]) -> Vec<(&str, usize)> {
    let mut found = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if !token.is_ident("acloud_rights") {
            continue;
        }
        let Some(next) = lex::after_colons(tokens, index) else {
            continue;
        };
        let end = if tokens[next].is_open('{') {
            lex::matching_close(tokens, next).unwrap_or(next)
        } else {
            next
        };
        for token in &tokens[next..=end] {
            if let Some(name) = token.ident() {
                found.push((name, token.start));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::found;

    fn run(repo: &Repo) -> Result<Findings> {
        let mut findings = Findings::default();
        judge(repo, &mut findings)?;
        Ok(findings)
    }

    fn problems(path: &str, source: &str) -> Vec<String> {
        let files = [("crates/rights/src/lib.rs", ""), (path, source)];
        found(run, &files)
            .violations
            .into_iter()
            .map(|violation| violation.problem)
            .collect()
    }

    #[test]
    fn a_public_writer_of_rights_says_who() {
        let writer = "const GONE: &str = \"DELETE FROM plugin_resources\";
            async fn gone(c: &mut PgConnection) { sqlx::query(GONE).execute(c).await }
            pub async fn forget(c: &mut PgConnection, app: &str) { gone(c).await }";
        let asked = writer.replace("app: &str", "by: &By<'_>");
        let at = "crates/rights/src/a.rs";

        assert_eq!(
            problems(at, writer),
            ["forget writes without saying who does it"]
        );
        assert!(problems(at, &asked).is_empty());
    }

    #[test]
    fn only_apps_names_what_changes_grants() {
        let source = "use acloud_rights::{Grant, give}; fn a() { acloud_rights::connect() }";

        assert_eq!(
            problems("crates/platform/src/a.rs", source),
            [
                "give is called past apps::permit",
                "connect is called past apps::permit"
            ]
        );
        assert!(problems("crates/apps/src/a.rs", source).is_empty());
        assert!(problems("crates/core/tests/a.rs", source).is_empty());
        assert!(problems("server/src/a.rs", "use acloud_rights::Grant;").is_empty());
    }
}
