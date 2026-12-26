use crate::ci::env::Env;
use crate::error::{Error, Result};
use regex::Regex;
use std::io::Write;

const TITLE: &str =
    r"^(feat|fix|perf|refactor|docs|style|test|build|ci|chore|revert)(\([a-z0-9._/-]+\))?!?: .+$";
pub const TITLE_VARIABLE: &str = "PR_TITLE";
const SERVER_ONLY: &[&str] = &["acloud-core", "acloud-api", "wasmtime", "sqlx", "reqwest"];
pub const PLUGIN_TREE: &[&str] = &[
    "tree",
    "--locked",
    "-p",
    "acloud-plugins",
    "--no-default-features",
    "-e",
    "normal,build",
    "--prefix",
    "none",
];

pub fn title_is_conventional(title: &str) -> Result<bool> {
    let pattern = Regex::new(TITLE).map_err(|e| Error::new(e.to_string()))?;
    Ok(pattern.is_match(title))
}

pub fn pr_title(title: &str, out: &mut impl Write) -> Result<bool> {
    let ok = title_is_conventional(title)?;
    if ok {
        writeln!(out, "PR title follows Conventional Commits: {title}")?;
    } else {
        writeln!(
            out,
            "PR title must follow Conventional Commits (e.g. 'feat: ...', 'fix(mail): ...'). Got: {title}"
        )?;
    }
    Ok(ok)
}

pub fn server_dependencies(tree: &str) -> Vec<&str> {
    tree.lines()
        .filter(|line| {
            line.split_once(' ')
                .is_some_and(|(name, _)| SERVER_ONLY.contains(&name))
        })
        .collect()
}

pub fn plugin_deps(env: &Env, out: &mut impl Write) -> Result<bool> {
    let output = env.command("cargo").args(PLUGIN_TREE).output()?;
    if !output.status.success() {
        writeln!(out, "{}", String::from_utf8_lossy(&output.stderr))?;
        return Ok(false);
    }
    let tree = String::from_utf8_lossy(&output.stdout);
    let found = server_dependencies(&tree);
    for line in &found {
        writeln!(out, "Plugin CLI pulled in server dependencies: {line}")?;
    }
    writeln!(out, "{} dependency lines checked", tree.lines().count())?;
    Ok(found.is_empty() && !tree.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conventional_titles_pass_and_others_fail() {
        for good in ["feat: x", "fix(mail): y", "perf!: z", "chore(a.b/c-d)!: e"] {
            assert!(title_is_conventional(good).unwrap(), "{good}");
        }
        for bad in [
            "Feat: x",
            "fix(Mail): y",
            "fix:y",
            "fix: ",
            "update",
            "x\nfix: y",
        ] {
            assert!(!title_is_conventional(bad).unwrap(), "{bad}");
        }
    }

    #[test]
    fn server_crates_in_the_plugin_tree_are_found_by_exact_name() {
        let tree = "acloud-plugins v0.5.3\nsqlx v0.8.6\nsqlx-core v0.8.6\nserde v1.0.0\n";
        assert_eq!(server_dependencies(tree), ["sqlx v0.8.6"]);
    }
}
