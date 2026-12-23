use super::run;
use crate::repo::Repo;
use crate::report::Findings;
use crate::testkit::fixture;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

const LIST: &str = "docs/app-logic.toml";

fn list(mail: usize, calls: usize) -> String {
    format!(
        "[migrations]\nfrozen = [\"0001_core.sql\", \"0403_sharing_and_scheduling.sql\", \"0500_mail.sql\"]\n\n\
         [calendar]\nlines = 0\npaths = [\"crates/core/migrations/0403_sharing_and_scheduling.sql\"]\n\n\
         [mail]\nlines = {mail}\npaths = [\"crates/core/src/mail/\", \"crates/core/migrations/*_mail*\"]\n\n\
         [calls]\nlines = {calls}\npaths = [\"crates/core/src/mail/ring.rs\"]\n\n\
         [general]\n\"crates/platform/src/host_call.rs\" = \"calls between plugins\"\n"
    )
}

fn checked(dir: &TempDir) -> Findings {
    run(&Repo::new(dir.path())).unwrap()
}

fn problems(findings: &Findings) -> Vec<String> {
    let line = |v: &crate::report::Violation| format!("{}: {}", v.file, v.problem);
    findings.violations.iter().map(line).collect()
}

fn one_problem(dir: &TempDir, part: &str) {
    let found = problems(&checked(dir));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains(part), "{found:?}");
}

fn passes(dir: &TempDir) {
    assert_eq!(problems(&checked(dir)), Vec::<String>::new());
}

fn git(dir: &Path, arguments: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(arguments)
        .status()
        .unwrap();
    assert!(status.success());
}

fn commit(dir: &Path) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-qm", "step"]);
}

fn committed(mail: usize) -> TempDir {
    let dir = fixture(&[(LIST, &list(mail, 0))]);
    let lines = "a\n".repeat(mail);
    write(&dir, "crates/core/src/mail/a.rs", &lines);
    git(dir.path(), &["init", "-q", "-b", "main"]);
    commit(dir.path());
    dir
}

fn write(dir: &TempDir, rel: &str, text: &str) {
    let path = dir.path().join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn grow(dir: &TempDir, mail: usize) {
    write(dir, "crates/core/src/mail/a.rs", &"a\n".repeat(mail));
    write(dir, LIST, &list(mail, 0));
}

#[test]
fn a_field_within_its_number_passes() {
    let dir = fixture(&[
        (LIST, &list(2, 0)),
        ("crates/core/src/mail/a.rs", "a\nb\n"),
        ("crates/core/migrations/0500_mail.sql", "a\n"),
    ]);
    passes(&dir);
}

#[test]
fn more_lines_than_allowed_fail_and_point_to_the_provider() {
    let dir = fixture(&[(LIST, &list(1, 0)), ("crates/core/src/mail/a.rs", "a\nb\n")]);
    one_problem(&dir, "mail has 2 lines, 1 are allowed");
    let fix = &checked(&dir).violations[0].fix;
    assert!(fix.contains("provider or the plugin"), "{fix}");
    assert!(
        fix.contains("docs/platform-2/service-interface.md"),
        "{fix}"
    );
}

#[test]
fn lines_that_went_away_ask_for_a_lower_number() {
    let dir = fixture(&[(LIST, &list(5, 0)), ("crates/core/src/mail/a.rs", "a\n")]);
    one_problem(&dir, "lower `lines` of mail to 1");
}

#[test]
fn the_longest_path_decides_which_field_a_file_counts_for() {
    let dir = fixture(&[(LIST, &list(0, 1)), ("crates/core/src/mail/ring.rs", "a\n")]);
    passes(&dir);
}

#[test]
fn tests_do_not_count() {
    let inline = "fn a() {}\n#[cfg(test)]\nmod tests {\n    fn b() {}\n}\n";
    let dir = fixture(&[
        (LIST, &list(1, 0)),
        ("crates/core/src/mail/a.rs", inline),
        ("crates/core/src/mail/tests/b.rs", "a\n"),
        ("crates/core/src/mail/a_tests.rs", "a\n"),
        ("server/resources/js/mail.test.ts", "a\n"),
        ("crates/mail/tests/imap.rs", "a\n"),
    ]);
    passes(&dir);
}

#[test]
fn a_file_that_names_a_field_outside_the_list_fails() {
    for rel in [
        "server/src/support/mail_digest.rs",
        "server/resources/js/features/chat/A.tsx",
        "server/resources/js/ui/CalendarPicker.tsx",
        "crates/contacts/src/lib.rs",
        "crates/platform/wit/calls.wit",
    ] {
        let dir = fixture(&[(LIST, &list(0, 0)), (rel, "a\n")]);
        one_problem(&dir, "is not in the list");
    }
}

#[test]
fn words_that_only_contain_a_field_name_are_general() {
    let dir = fixture(&[
        (LIST, &list(0, 0)),
        ("server/src/support/email.rs", "a\n"),
        ("server/resources/js/ui/useCallback.ts", "a\n"),
        ("crates/core/src/schedule.rs", "a\n"),
        ("crates/platform/src/host_call.rs", "a\n"),
    ]);
    passes(&dir);
}

#[test]
fn a_general_entry_is_one_file() {
    let text = "[general]\n\"crates/core/src/chat/\" = \"everything\"\n";
    let dir = fixture(&[(LIST, text)]);
    one_problem(&dir, "a general entry names one file");
}

#[test]
fn a_raised_number_fails_before_and_after_the_commit() {
    let dir = committed(2);
    grow(&dir, 3);
    one_problem(&dir, "went up from 2 to 3");
    commit(dir.path());
    one_problem(&dir, "went up from 2 to 3");
}

#[test]
fn a_raised_number_on_a_branch_is_compared_with_main() {
    let dir = committed(2);
    git(dir.path(), &["switch", "-qc", "work"]);
    grow(&dir, 3);
    commit(dir.path());
    write(&dir, "other", "a\n");
    commit(dir.path());
    one_problem(&dir, "went up from 2 to 3");
}

#[test]
fn a_lowered_number_passes() {
    let dir = committed(2);
    grow(&dir, 1);
    passes(&dir);
}

#[test]
fn without_git_the_comparison_is_skipped_aloud() {
    let dir = fixture(&[(LIST, &list(1, 0)), ("crates/core/src/mail/a.rs", "a\n")]);
    let findings = checked(&dir);
    assert!(!findings.failed());
    assert_eq!(findings.skipped.len(), 1);
    assert!(findings.skipped[0].contains("git"));
}

#[test]
fn a_removed_list_or_field_fails() {
    let dir = committed(2);
    std::fs::remove_file(dir.path().join(LIST)).unwrap();
    one_problem(&dir, "was removed");
    write(&dir, LIST, "[calls]\nlines = 0\npaths = []\n");
    let found = problems(&checked(&dir));
    assert!(
        found.iter().any(|p| p.contains("mail left the list")),
        "{found:?}"
    );
}

fn migrated(name: &str, sql: &str) -> TempDir {
    fixture(&[
        (LIST, &list(0, 0)),
        (
            "crates/core/migrations/0001_core.sql",
            "CREATE TABLE users (id bigint);\nCREATE TABLE agent_calls (id bigint);\n",
        ),
        (
            "crates/core/migrations/0403_sharing_and_scheduling.sql",
            "CREATE TABLE IF NOT EXISTS dav_inbox (id bigint);\n",
        ),
        (
            "crates/core/migrations/0500_mail.sql",
            "CREATE TABLE mail_messages (id bigint);\n",
        ),
        (&format!("crates/core/migrations/{name}"), sql),
    ])
}

#[test]
fn a_new_migration_may_drop_or_hand_over_a_field() {
    let sql = "-- mail leaves; it is gone\nDROP TABLE mail_messages CASCADE;\nDELETE FROM users WHERE id IN (SELECT id FROM dav_inbox WHERE 'a;b' = 'c');\nREVOKE ALL ON mail_messages FROM acloud;\nALTER TABLE mail_messages SET SCHEMA mail;\nALTER TABLE mail.mail_messages OWNER TO mail;\n";
    passes(&migrated("1200_mail_leaves.sql", sql));
}

#[test]
fn a_new_migration_that_adds_to_a_field_fails() {
    for (name, sql) in [
        (
            "1200_more_mail.sql",
            "CREATE TABLE users_more (id bigint);\n",
        ),
        ("1200_more.sql", "CREATE TABLE chat_polls (id bigint);\n"),
        (
            "1200_more.sql",
            "ALTER TABLE dav_inbox ADD COLUMN x text;\n",
        ),
        (
            "1200_more.sql",
            "DROP INDEX a;\nUPDATE mail_messages SET id = 1;\n",
        ),
        (
            "1200_more.sql",
            "ALTER TABLE mail_messages ADD x int, OWNER TO mail;\n",
        ),
    ] {
        one_problem(&migrated(name, sql), "is not in the list");
    }
}

#[test]
fn a_general_table_that_shares_a_word_stays_general() {
    let sql = "ALTER TABLE agent_calls ADD COLUMN x text;\nALTER TABLE users ADD COLUMN email_seen boolean;\n";
    passes(&migrated("1200_agents.sql", sql));
}

#[test]
fn the_frozen_migrations_only_stay_or_go() {
    let dir = committed(2);
    let grown = list(2, 0).replace("\"0500_mail.sql\"", "\"0500_mail.sql\", \"1200_mail.sql\"");
    write(&dir, LIST, &grown);
    one_problem(&dir, "was added to the frozen migrations");
}
