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

pub(crate) fn allows(interface: &str, function: &str) -> bool {
    READING
        .iter()
        .any(|(name, functions)| *name == interface && functions.contains(&function))
}

#[cfg(test)]
mod tests;
