use crate::error::Result;
use crate::lex::{self, Token};
use crate::repo::Repo;
use crate::report::Findings;

const PROBLEM: &str = "this test gets a database without tables: its crate has no migrations";
const FIX: &str = "write #[sqlx::test(migrations = \"../core/migrations\")].";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    for file in repo.own_files("", &["rs"])? {
        let Some(home) = home(&file.rel) else {
            continue;
        };
        findings.scanned += 1;
        if repo.dir_exists(&format!("{home}/migrations")) {
            continue;
        }
        let tokens = lex::tokens(&file.text).unwrap_or_default();
        for offset in plain_tests(&tokens) {
            findings.at(&file, offset, PROBLEM, FIX);
        }
    }
    Ok(findings)
}

fn home(rel: &str) -> Option<&str> {
    if rel.starts_with("server/") {
        return Some("server");
    }
    let name = rel.strip_prefix("crates/")?.split('/').next()?;
    rel.get(.."crates/".len() + name.len())
}

fn plain_tests(tokens: &[Token]) -> impl Iterator<Item = usize> {
    tokens.windows(5).filter_map(|part| {
        let is_plain = part[0].is_ident("sqlx")
            && part[1].is_punct(':')
            && part[2].is_punct(':')
            && part[3].is_ident("test")
            && part[4].kind == lex::Kind::Close(']');
        is_plain.then_some(part[0].start)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::found;

    #[test]
    fn a_plain_database_test_needs_migrations_in_its_crate() {
        let plain = "#[sqlx::test]\nasync fn a(db: PgPool) {}\n";
        let named = "#[sqlx::test(migrations = \"../core/migrations\")]\nasync fn a() {}\n";
        let files = [
            ("crates/core/migrations/0001.sql", ""),
            ("crates/core/tests/a.rs", plain),
            ("crates/platform/tests/plain.rs", plain),
            ("crates/platform/tests/named.rs", named),
        ];
        let violations = found(run, &files).violations;

        let places: Vec<_> = violations.iter().map(|one| one.file.as_str()).collect();
        assert_eq!(places, ["crates/platform/tests/plain.rs"]);
    }
}
