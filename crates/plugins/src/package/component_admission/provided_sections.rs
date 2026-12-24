use crate::manifest_sections::{EventSection, ProvidesSection};

use super::component_sections::{are_distinct, are_translations, is_word};

const OF_THE_SERVER: [&str; 8] = [
    "wasi:",
    "acloud:platform/",
    "acloud:broker/",
    "acloud:http/",
    "acloud:page/",
    "acloud:serve/",
    "acloud:service/",
    "acloud:shell/",
];
const MAX_NAME: usize = 64;

pub fn is_field_interface(name: &str) -> bool {
    let Some((package, interface)) = name.split_once('/') else {
        return false;
    };
    let Some((namespace, package)) = package.split_once(':') else {
        return false;
    };
    [namespace, package, interface]
        .iter()
        .all(|part| is_word(part, MAX_NAME, b"-"))
        && !OF_THE_SERVER.iter().any(|prefix| name.starts_with(prefix))
}

pub(super) fn are_provided(found: &[ProvidesSection]) -> bool {
    are_distinct(found.iter().map(|one| &one.interface)) && found.iter().all(is_provided)
}

fn is_provided(one: &ProvidesSection) -> bool {
    let functions: Vec<&String> = one.reads.iter().chain(&one.changes).collect();
    is_field_interface(&one.interface)
        && !functions.is_empty()
        && functions.iter().all(|name| is_word(name, MAX_NAME, b"-"))
        && are_distinct(functions.into_iter())
        && are_translations(&one.title)
        && are_translations(&one.text)
}

pub(super) fn are_events(found: &[EventSection], provided: &[ProvidesSection]) -> bool {
    are_distinct(found.iter().map(|one| &one.name))
        && found.iter().all(|one| {
            is_word(&one.name, MAX_NAME, b"._-")
                && is_word(&one.subject, MAX_NAME, b"._-")
                && are_translations(&one.text)
                && one
                    .interface
                    .as_ref()
                    .is_none_or(|name| provided.iter().any(|found| found.interface == *name))
        })
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, path::Path};

    use super::{OF_THE_SERVER, is_field_interface};

    const CONTRACTS: [&str; 5] = [
        "crates/api/wit/acloud-http",
        "crates/api/wit/acloud-serve",
        "crates/platform/wit",
        "crates/runtime/wit",
        "docs/platform-2/interfaces",
    ];

    fn packages(folder: &Path) -> Vec<String> {
        let files = std::fs::read_dir(folder).expect("a folder of contracts");
        files
            .map(|file| file.expect("a file").path())
            .filter(|path| path.extension().is_some_and(|end| end == "wit"))
            .filter_map(|path| {
                let text = std::fs::read_to_string(path).expect("a contract");
                let package = text
                    .lines()
                    .find_map(|line| line.strip_prefix("package "))?;
                package.split('@').next().map(|name| format!("{name}/"))
            })
            .collect()
    }

    #[test]
    fn no_interface_of_the_server_counts_as_one_of_an_app() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let found: BTreeSet<String> = CONTRACTS
            .iter()
            .flat_map(|folder| packages(&root.join(folder)))
            .collect();

        assert!(found.contains("acloud:shell/"), "{found:?}");
        for package in &found {
            assert!(OF_THE_SERVER.contains(&package.as_str()), "{package}");
            assert!(!is_field_interface(&format!("{package}handler")));
        }
        assert!(is_field_interface("acloud:mail/mailbox"));
    }
}
