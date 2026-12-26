use crate::error::Result;
use crate::lex::{self, Token};
use crate::repo::Repo;

pub fn problem(repo: &Repo, reference: &str) -> Result<Option<String>> {
    let mut base = None;
    for single in reference.split(';').map(str::trim) {
        let full = match (&base, single.contains(" :: ") || single.contains('/')) {
            (Some(prefix), false) => format!("{prefix} :: {single}"),
            _ => single.to_owned(),
        };
        if let Some(found) = single_problem(repo, &full)? {
            return Ok(Some(found));
        }
        if base.is_none() {
            base = full.split("::").next().map(|p| p.trim().to_owned());
        }
    }
    Ok(None)
}

fn single_problem(repo: &Repo, reference: &str) -> Result<Option<String>> {
    let parts: Vec<&str> = reference.split("::").map(str::trim).collect();
    let (Some(path), Some(name)) = (parts.first(), parts.last()) else {
        return Ok(Some(format!(
            "test `{reference}` must look like `path/to/file.rs::test_name`"
        )));
    };
    if parts.len() < 2 {
        return Ok(Some(format!(
            "test `{reference}` must look like `path/to/file.rs::test_name`"
        )));
    }
    let modules = &parts[1..parts.len() - 1];
    let Some(file) = resolve_file(repo, path, modules) else {
        return Ok(Some(format!("test file for `{reference}` does not exist")));
    };
    let Some(text) = repo.read(&file)? else {
        return Ok(Some(format!("test file {file} does not exist")));
    };
    if file.ends_with(".rs") {
        return Ok(rust_problem(&file, name, &text));
    }
    if file.ends_with(".ts") || file.ends_with(".tsx") {
        let present = text.contains(name);
        return Ok((!present).then(|| format!("{file} has no test titled `{name}`")));
    }
    Ok(Some(format!(
        "{file} is neither a Rust nor a TypeScript test file"
    )))
}

fn resolve_file(repo: &Repo, path: &str, modules: &[&str]) -> Option<String> {
    if modules.is_empty() {
        return [path.to_owned(), format!("{path}.rs")]
            .into_iter()
            .find(|candidate| repo.file_exists(candidate));
    }
    let joined = format!("{path}/{}", modules.join("/"));
    [format!("{joined}.rs"), format!("{joined}/mod.rs")]
        .into_iter()
        .find(|candidate| repo.file_exists(candidate))
}

fn rust_problem(file: &str, name: &str, text: &str) -> Option<String> {
    let tokens = match lex::tokens(text) {
        Ok(tokens) => tokens,
        Err(message) => return Some(format!("{file}: {message}")),
    };
    let Some(at) = tokens
        .windows(2)
        .position(|w| w[0].is_ident("fn") && w[1].is_ident(name))
    else {
        return Some(format!("{file} has no function `{name}`"));
    };
    let is_test = tokens[..at]
        .iter()
        .rev()
        .take_while(|t| !t.is_punct(';') && !matches!(t.kind, lex::Kind::Close('}')))
        .any(|t: &Token| t.is_ident("test"));
    (!is_test).then(|| format!("function `{name}` in {file} is not marked as a test"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    fn check(reference: &str) -> Option<String> {
        let dir = fixture(&[
            (
                "crates/core/tests/a.rs",
                "#[sqlx::test]\nasync fn real_test() {}\nfn helper() {}\n",
            ),
            (
                "crates/core/tests/it/a.rs",
                "#[sqlx::test]\nasync fn real_test() {}\n",
            ),
            (
                "server/resources/js/a.test.tsx",
                "test('uploads a file', () => {});\n",
            ),
        ]);
        problem(&Repo::new(dir.path()), reference).unwrap()
    }

    #[test]
    fn existing_rust_and_typescript_tests_pass() {
        assert!(check("crates/core/tests/a.rs::real_test").is_none());
        assert!(check("server/resources/js/a.test.tsx::uploads a file").is_none());
    }

    #[test]
    fn missing_file_function_non_test_and_bad_format_fail() {
        assert!(check("nope.rs::x").unwrap().contains("does not exist"));
        assert!(check("crates/core/tests/a :: real_test").is_none());
        assert!(check("crates/core/tests/it :: a::real_test; a::real_test").is_none());
        assert!(
            check("crates/core/tests/it :: a::real_test; a::gone")
                .unwrap()
                .contains("no function")
        );
        assert!(check("crates/core/tests/it :: a::real_test").is_none());
        assert!(
            check("crates/core/tests/it :: a::gone")
                .unwrap()
                .contains("no function")
        );
        assert!(
            check("crates/core/tests/a.rs::gone")
                .unwrap()
                .contains("no function")
        );
        assert!(
            check("crates/core/tests/a.rs::helper")
                .unwrap()
                .contains("not marked")
        );
        assert!(
            check("crates/core/tests/a.rs")
                .unwrap()
                .contains("must look like")
        );
        assert!(
            check("server/resources/js/a.test.tsx::other")
                .unwrap()
                .contains("no test titled")
        );
    }
}
