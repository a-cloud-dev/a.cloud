use std::path::Path;
use std::process::Command;

use super::run;
use crate::repo::Repo;
use crate::testkit::fixture;

const LIST: &str = "docs/web-hooks.toml";
const HOOK: &str = "server/resources/js/ui/hooks/useWidth.ts";
const FIRST: &str = "server/resources/js/ui/A.tsx";
const SECOND: &str = "server/resources/js/ui/B.tsx";
const EXPORT: &str = "export function useWidth() {}\n";
const IMPORT: &str = "import { useWidth } from './hooks/useWidth'\n";
const LISTENERS: &str = "const listeners = new Set<() => void>()\n";

fn problems(root: &Path) -> Vec<String> {
    let findings = run(&Repo::new(root)).unwrap();
    let line = |v: &crate::report::Violation| format!("{}:{}: {}", v.file, v.line, v.problem);
    findings.violations.iter().map(line).collect()
}

fn found(files: &[(&str, &str)]) -> Vec<String> {
    problems(fixture(files).path())
}

fn git(dir: &Path, arguments: &[&str]) {
    let who = [
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.invalid",
    ];
    let command = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(who)
        .args(arguments)
        .status();
    assert!(command.unwrap().success());
}

#[test]
fn a_shared_hook_needs_two_using_files_and_tests_do_not_count() {
    let test = "server/resources/js/ui/A.test.tsx";
    assert_eq!(
        found(&[(HOOK, EXPORT), (FIRST, IMPORT), (test, IMPORT)]),
        [format!(
            "{HOOK}:1: `useWidth` is a shared hook with 1 using file(s), 2 are needed"
        )]
    );
    assert!(found(&[(HOOK, EXPORT), (FIRST, IMPORT), (SECOND, IMPORT)]).is_empty());
}

#[test]
fn a_hook_beside_its_only_user_is_fine() {
    let beside = "server/resources/js/ui/useWidth.ts";
    assert!(found(&[(beside, EXPORT), (FIRST, IMPORT)]).is_empty());
}

#[test]
fn a_using_file_imports_the_hook_from_its_own_file() {
    let other = "import { useWidth } from './useHeight'\n";
    assert_eq!(
        found(&[(HOOK, EXPORT), (FIRST, IMPORT), (SECOND, other)]).len(),
        1
    );
}

#[test]
fn two_exported_hooks_with_one_name_fail() {
    let twin = "server/resources/js/ui/useWidth.ts";
    let first = "server/resources/js/features/files/useWidth.ts";
    assert_eq!(
        found(&[(first, EXPORT), (twin, EXPORT)]),
        [format!("{twin}:1: `useWidth` is also exported by {first}")]
    );
}

#[test]
fn a_listener_set_by_hand_is_only_allowed_in_the_store() {
    let store = "server/resources/js/ui/store.ts";
    assert_eq!(
        found(&[(store, LISTENERS), (FIRST, LISTENERS)]),
        [format!("{FIRST}:1: keeps a set of listeners by hand")]
    );
}

#[test]
fn listed_cases_pass_and_a_case_in_order_leaves_the_list() {
    let list = "[single_use]\nuseWidth = \"until step 4\"\n";
    assert!(found(&[(LIST, list), (HOOK, EXPORT), (FIRST, IMPORT)]).is_empty());
    assert_eq!(
        found(&[
            (LIST, list),
            (HOOK, EXPORT),
            (FIRST, IMPORT),
            (SECOND, IMPORT)
        ]),
        [format!(
            "{LIST}:1: `useWidth` is in order now: take it off the list"
        )]
    );
}

#[test]
fn the_list_never_grows() {
    let dir = fixture(&[(LIST, "[own_listeners]\n"), (FIRST, "")]);
    git(dir.path(), &["init", "-q", "-b", "main"]);
    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-qm", "step"]);
    let list = format!("[own_listeners]\n\"{FIRST}\" = \"because\"\n");
    std::fs::write(dir.path().join(FIRST), LISTENERS).unwrap();
    std::fs::write(dir.path().join(LIST), list).unwrap();
    assert_eq!(
        problems(dir.path()),
        [format!("{LIST}:1: `{FIRST}` was added to the list")]
    );
}
