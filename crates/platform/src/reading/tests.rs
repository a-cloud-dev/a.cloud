use std::collections::BTreeSet;
use std::fs;

use acloud_runtime::PlatformInterface;

use super::READING;
use crate::blobs::wire::BlobCall;
use crate::config::wire::ConfigCall;
use crate::directory::wire::DirectoryCall;
use crate::events::EventCall;
use crate::farewells::wire::FarewellCall;
use crate::identity::IdentityCall;
use crate::jobs::JobCall;
use crate::live::wire::LiveCall;
use crate::log::wire::LogCall;
use crate::mail_submission::wire::MailCall;
use crate::notifications::wire::NotificationCall;
use crate::package_files::PackageFileCall;
use crate::peers::wire::PeerCall;
use crate::profiles::ProfileCall;
use crate::search::wire::SearchCall;
use crate::secrets::wire::SecretCall;
use crate::servers::wire::ServerCall;
use crate::sql::SqlCall;
use crate::transactions::wire::TransactionCall;
use crate::webhooks::wire::WebhookCall;

const ROUTED: &[(&str, &[(&str, bool)])] = &[
    ("secrets", SecretCall::FUNCTIONS),
    ("peers", PeerCall::FUNCTIONS),
    ("identity", IdentityCall::FUNCTIONS),
    ("farewells", FarewellCall::FUNCTIONS),
    ("live", LiveCall::FUNCTIONS),
    ("blobs", BlobCall::FUNCTIONS),
    ("package-files", PackageFileCall::FUNCTIONS),
    ("mail-submission", MailCall::FUNCTIONS),
    ("directory", DirectoryCall::FUNCTIONS),
    ("profiles", ProfileCall::FUNCTIONS),
    ("config", ConfigCall::FUNCTIONS),
    ("webhooks", WebhookCall::FUNCTIONS),
    ("servers", ServerCall::FUNCTIONS),
    ("log", LogCall::FUNCTIONS),
    ("transactions", TransactionCall::FUNCTIONS),
    ("sql", SqlCall::FUNCTIONS),
    ("search", SearchCall::FUNCTIONS),
    ("notifications", NotificationCall::FUNCTIONS),
    ("jobs", JobCall::FUNCTIONS),
    ("events", EventCall::FUNCTIONS),
];

const PROVIDED_BY_PLUGINS: &str = "assistant-tools.wit";

const DECIDED_BY_ARGUMENTS: &[(&str, &[&str])] = &[("http-client", &["send"])];

const CHANGING: &[(&str, &[&str])] = &[
    (
        "authorization",
        &[
            "grant",
            "grant-many",
            "register",
            "register-shared",
            "revoke",
            "transfer",
            "unregister",
        ],
    ),
    (
        "files",
        &["changes", "create", "replace", "replace-end", "set-preview"],
    ),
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
    for (name, functions) in ROUTED {
        let named = functions.iter().map(|(function, _)| *function);
        decided.extend(named.map(|function| ((*name).to_owned(), function.to_owned())));
    }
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

const READ_BEFORE_THE_SPLIT: &[(&str, &[&str])] = &[
    (
        "authorization",
        &[
            "check",
            "my-actions",
            "grants",
            "accessible",
            "allowed",
            "people",
        ],
    ),
    ("blobs", &["get", "read"]),
    ("config", &["address", "get"]),
    (
        "directory",
        &[
            "accounts",
            "by-address",
            "find",
            "lookup",
            "members",
            "positions",
            "time-zones",
        ],
    ),
    (
        "files",
        &[
            "get", "children", "granted", "open", "reading", "readers", "mine", "open-for",
            "still", "picture",
        ],
    ),
    ("farewells", &["given-to", "new-owner", "things"]),
    ("identity", &["caller", "current", "lookup", "standing-of"]),
    ("live", &["read"]),
    ("log", &["write"]),
    ("mail-submission", &["identities", "submissions"]),
    ("package-files", &["get", "list", "read"]),
    ("peers", &["is-installed"]),
    ("profiles", &["allowed"]),
    ("search", &["find", "newest", "sift"]),
    ("secrets", &["is-set", "sign", "sign-jwt"]),
    ("servers", &["list"]),
    ("sql", &["query"]),
    (
        "transactions",
        &[
            "begin",
            "commit",
            "rollback",
            "savepoint",
            "release-savepoint",
            "rollback-to-savepoint",
        ],
    ),
];

#[test]
fn every_function_reads_or_changes_as_before_the_split() {
    let mut reading: BTreeSet<(String, String)> = listed(READING).into_iter().collect();
    for (name, functions) in ROUTED {
        let of_it = functions.iter().filter(|(_, is_reading)| *is_reading);
        reading.extend(of_it.map(|(function, _)| ((*name).to_owned(), (*function).to_owned())));
    }

    let before: BTreeSet<(String, String)> = listed(READ_BEFORE_THE_SPLIT).into_iter().collect();

    assert_eq!(reading, before);
}
