use crate::error::{Error, Result};
use regex::Regex;
use std::io::Write;

const TITLE: &str =
    r"^(feat|fix|perf|refactor|docs|style|test|build|ci|chore|revert)(\([a-z0-9._/-]+\))?!?: .+$";
pub const TITLE_VARIABLE: &str = "PR_TITLE";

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
}
