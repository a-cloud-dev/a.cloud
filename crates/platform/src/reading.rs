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
    (
        "files",
        &[
            "get", "children", "granted", "open", "reading", "readers", "mine", "open-for",
            "still", "picture",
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
