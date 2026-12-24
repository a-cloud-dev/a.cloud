use acloud_runtime::Val;

use crate::convert::field;

fn only_gets(args: &[Val]) -> bool {
    let Some(request) = args.first() else {
        return false;
    };
    matches!(field(request, "method"), Ok(Val::Enum(method)) if method == "get")
}

const READING: &[(&str, &[&str])] = &[
    (
        "authorization",
        &["check", "my-actions", "grants", "accessible", "allowed"],
    ),
    ("blobs", &["get", "read"]),
    ("calls", &["available", "active"]),
    (
        "chat",
        &[
            "rooms",
            "summaries",
            "open",
            "read",
            "events",
            "find",
            "changes-since",
            "who-types",
            "open-media",
        ],
    ),
    (
        "collections",
        &[
            "all",
            "entries",
            "categories",
            "objects",
            "get",
            "between",
            "changes",
            "shares",
        ],
    ),
    ("config", &["get"]),
    ("directory", &["find", "lookup"]),
    ("files", &["get", "children", "granted", "open"]),
    ("identity", &["current", "lookup"]),
    ("live", &["read"]),
    ("log", &["write"]),
    (
        "mail",
        &[
            "mailboxes",
            "labels",
            "threads",
            "thread-headers",
            "messages",
            "display",
            "open-part",
            "source",
            "recent-people",
            "changes-since",
        ],
    ),
    (
        "mail-delivery",
        &["get-rules", "get-vacation", "get-signature"],
    ),
    ("mail-submission", &["identities", "submissions"]),
    (
        "scheduling",
        &["invitations", "addresses", "my-addresses", "free-busy"],
    ),
    ("search", &["find"]),
    ("secrets", &["is-set", "sign-jwt"]),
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

pub(crate) fn allows(interface: &str, function: &str, args: &[Val]) -> bool {
    if interface == "http-client" {
        return function == "send" && only_gets(args);
    }
    READING
        .iter()
        .any(|(name, functions)| *name == interface && functions.contains(&function))
}

#[cfg(test)]
mod tests;
