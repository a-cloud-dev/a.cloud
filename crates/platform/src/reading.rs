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
    ("config", &["get"]),
    (
        "directory",
        &["accounts", "by-address", "find", "lookup", "members"],
    ),
    ("files", &["get", "children", "granted", "open"]),
    ("identity", &["caller", "current", "lookup"]),
    ("live", &["read"]),
    ("log", &["write"]),
    ("mail-submission", &["identities", "submissions"]),
    ("peers", &["is-installed"]),
    ("search", &["find"]),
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
