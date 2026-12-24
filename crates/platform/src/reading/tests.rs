use std::collections::BTreeSet;
use std::fs;

use acloud_runtime::PlatformInterface;

use super::READING;

const PROVIDED_BY_PLUGINS: &str = "assistant-tools.wit";

const DECIDED_BY_ARGUMENTS: &[(&str, &[&str])] = &[("http-client", &["send"])];

const CHANGING: &[(&str, &[&str])] = &[
    (
        "authorization",
        &[
            "grant",
            "register",
            "register-shared",
            "revoke",
            "transfer",
            "unregister",
        ],
    ),
    (
        "blobs",
        &[
            "[method]upload.write",
            "[static]upload.create",
            "[static]upload.finish",
            "keep",
            "release",
        ],
    ),
    ("calls", &["leave"]),
    (
        "chat",
        &[
            "change-membership",
            "create",
            "edit",
            "join",
            "leave",
            "mark-read",
            "react",
            "redact",
            "send",
            "set-notify",
            "set-role",
            "set-room",
            "set-typing",
        ],
    ),
    (
        "collections",
        &[
            "apply",
            "apply-quietly",
            "create",
            "delete",
            "grant",
            "leave",
            "revoke",
            "update",
        ],
    ),
    ("events", &["publish"]),
    ("files", &["create", "replace", "set-preview"]),
    ("jobs", &["cancel", "enqueue"]),
    (
        "live",
        &["changed", "clear", "guard", "revert", "seed", "tell"],
    ),
    (
        "mail",
        &[
            "create-mailbox",
            "delete-mailbox",
            "mark",
            "move-to",
            "remove",
            "rename-mailbox",
        ],
    ),
    (
        "mail-delivery",
        &["set-rules", "set-signature", "set-vacation"],
    ),
    ("mail-submission", &["cancel", "save-draft", "send"]),
    ("notifications", &["send", "withdraw"]),
    ("scheduling", &["respond"]),
    ("search", &["put", "remove"]),
    ("secrets", &["remove", "set"]),
    ("sql", &["execute"]),
    ("webhooks", &["close", "open", "set-secret"]),
];

fn every_function() -> BTreeSet<(String, String)> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/wit");
    let files: Vec<(String, String)> = fs::read_dir(folder)
        .expect("the wit folder")
        .map(|entry| entry.expect("a wit file").path())
        .filter(|path| !path.ends_with(PROVIDED_BY_PLUGINS))
        .map(|path| {
            let source = fs::read_to_string(&path).expect("readable wit");
            (path.display().to_string(), source)
        })
        .collect();
    let sources: Vec<(&str, &str)> = files
        .iter()
        .map(|(name, source)| (name.as_str(), source.as_str()))
        .collect();
    let interfaces = PlatformInterface::parse_package(&sources).expect("valid wit");
    let mut found = BTreeSet::new();
    for interface in &interfaces {
        let name = crate::session::name_of(interface.name());
        for function in interface.function_names() {
            found.insert((name.to_owned(), function.to_owned()));
        }
    }
    found
}

fn listed(list: &[(&str, &[&str])]) -> Vec<(String, String)> {
    list.iter()
        .flat_map(|(name, functions)| {
            functions
                .iter()
                .map(|function| ((*name).to_owned(), (*function).to_owned()))
        })
        .collect()
}

#[test]
fn every_platform_function_is_named_as_reading_or_changing() {
    let mut decided = listed(READING);
    decided.extend(listed(CHANGING));
    decided.extend(listed(DECIDED_BY_ARGUMENTS));
    let named: BTreeSet<(String, String)> = decided.iter().cloned().collect();
    assert_eq!(named.len(), decided.len(), "a function is listed twice");

    let existing = every_function();
    let forgotten: Vec<_> = existing.difference(&named).collect();
    let gone: Vec<_> = named.difference(&existing).collect();
    assert!(
        forgotten.is_empty(),
        "say in reading.rs or reading/tests.rs whether these read or change: {forgotten:?}"
    );
    assert!(gone.is_empty(), "these do not exist: {gone:?}");
}
