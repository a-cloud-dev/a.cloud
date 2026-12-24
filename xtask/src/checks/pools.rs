use super::escapes::{cfg_test_ranges, is_test_path};
use crate::error::Result;
use crate::lex;
use crate::repo::{Repo, is_vendored, line_of};
use crate::report::{Findings, Violation};

const BUILDER: &str = "crates/core/src/pools.rs";
const MAKERS: &[(&str, &str)] = &[
    ("PgPoolOptions", "new"),
    ("PgPool", "connect"),
    ("PgPool", "connect_with"),
    ("PgPool", "connect_lazy"),
    ("PgPool", "connect_lazy_with"),
];
const PROBLEM: &str = "a pool built here hands out connections that may still be in a transaction";
const FIX: &str =
    "build the pool from crate::pools::options() in crates/core, which checks every connection.";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    for file in repo.files("", &["rs"])? {
        let rel = file.rel.as_str();
        let is_product = rel.starts_with("crates/") || rel.starts_with("server/");
        if !is_product || rel == BUILDER || is_test_path(rel) || is_vendored(rel) {
            continue;
        }
        findings.scanned += 1;
        for offset in pools_built(&file.text) {
            let line = line_of(&file.text, offset);
            findings.push(Violation::new(rel, line, PROBLEM, FIX));
        }
    }
    Ok(findings)
}

fn pools_built(text: &str) -> Vec<usize> {
    let Ok(tokens) = lex::tokens(text) else {
        return Vec::new();
    };
    let in_tests = cfg_test_ranges(&tokens);
    tokens
        .windows(4)
        .enumerate()
        .filter(|(_, part)| part[1].is_punct(':') && part[2].is_punct(':'))
        .filter(|(_, part)| {
            MAKERS
                .iter()
                .any(|(of, make)| part[0].is_ident(of) && part[3].is_ident(make))
        })
        .filter(|(index, _)| {
            !in_tests
                .iter()
                .any(|(open, close)| (*open..*close).contains(index))
        })
        .map(|(_, part)| part[0].start)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::pools_built;

    #[test]
    fn a_pool_built_beside_the_builder_is_found() {
        let text = "fn a() { PgPoolOptions::new(); sqlx::PgPool::connect_lazy(url); }";

        assert_eq!(pools_built(text).len(), 2);
    }

    #[test]
    fn a_pool_of_a_test_is_left_alone() {
        let text = "#[cfg(test)]\nmod tests { fn a() { PgPoolOptions::new(); } }";

        assert_eq!(pools_built(text), Vec::<usize>::new());
    }
}
