use std::collections::BTreeSet;

use crate::error::Result;
use crate::repo::Repo;
use crate::report::Findings;
use crate::sources::server_routes;

const LIST_FILE: &str = "crates/plugins/src/served.rs";
const LIST: &str = "CORE_ROOTS";

pub fn run(repo: &Repo) -> Result<Findings> {
    let mut findings = Findings::default();
    let Some(source) = repo.read(LIST_FILE)? else {
        return Ok(findings);
    };
    let listed = listed(&source);
    for route in server_routes::registered(repo, &mut findings)? {
        let root = route.path.split('/').nth(1).unwrap_or_default();
        if is_root(root) && !listed.contains(root) {
            findings.add(
                &route.file,
                route.line,
                format!("an app could take /{root}, which the core serves"),
                "add the root to CORE_ROOTS in crates/plugins/src/served.rs",
            );
        }
    }
    Ok(findings)
}

fn is_root(root: &str) -> bool {
    let is_plain =
        |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte);
    !root.is_empty() && !root.starts_with('.') && root.bytes().all(is_plain)
}

fn listed(source: &str) -> BTreeSet<&str> {
    let after = source.split_once(LIST).map_or("", |(_, after)| after);
    let block = after.split_once("];").map_or("", |(block, _)| block);
    block.split('"').skip(1).step_by(2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_listed_roots_are_the_quoted_words() {
        let source = "pub const CORE_ROOTS: [&str; 2] = [\n    \"files\",\n    \"s\",\n];\n\"x\"";
        assert_eq!(listed(source), BTreeSet::from(["files", "s"]));
    }

    #[test]
    fn only_a_fixed_first_part_is_a_root() {
        assert!(is_root("files"));
        for other in ["", "{token}", ".well-known", "Autodiscover"] {
            assert!(!is_root(other), "{other}");
        }
    }
}
