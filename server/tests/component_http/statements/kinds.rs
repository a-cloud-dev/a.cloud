use std::collections::BTreeMap;
use std::fmt;

use acloud_core::testing::statements::{
    CHECK_AFTER_A_RELEASE, LOOKUP_OF_A_PLUGIN_STORE, SETTINGS_OF_A_NEW_CONNECTION,
};

use super::Bounds;
use super::proxy::Statement;

const ALLOWS: &str = include_str!("../../../../crates/core/sql/plugins/platform_grant.sql");
const SERVES: &str = include_str!("../../../../crates/core/sql/plugins/platform_member.sql");
const PLUGIN_ROLE: &str = "acl_l_";
const NOT_COUNTED: &str = "connect";

pub struct Counts {
    kinds: BTreeMap<&'static str, usize>,
    texts: BTreeMap<String, usize>,
}

fn kind(statement: &Statement) -> &'static str {
    let text = statement.text.trim();
    let start = text
        .split([' ', ';', '\n'])
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    if text.starts_with(SETTINGS_OF_A_NEW_CONNECTION) {
        return NOT_COUNTED;
    }
    if text == CHECK_AFTER_A_RELEASE {
        return "ping";
    }
    if ["BEGIN", "COMMIT", "ROLLBACK", "SAVEPOINT", "RELEASE", "SET"].contains(&start.as_str()) {
        return "transaction";
    }
    if statement.role.starts_with(PLUGIN_ROLE) {
        return "own";
    }
    by_table(text)
}

fn by_table(text: &str) -> &'static str {
    if text == ALLOWS.trim() || text == SERVES.trim() {
        return "grants";
    }
    let has = |parts: &[&str]| parts.iter().any(|part| text.contains(part));
    if has(&[LOOKUP_OF_A_PLUGIN_STORE]) {
        "schema"
    } else if has(&["INTO login_sessions"]) {
        "session"
    } else if has(&["FROM users", "JOIN users"]) {
        "person"
    } else if has(&["iam_"]) {
        "rules"
    } else if has(&[
        "sessions",
        "cache",
        "rate_limit",
        "throttle",
        "login_attempts",
    ]) {
        "session"
    } else {
        "other"
    }
}

impl Counts {
    pub fn of(statements: &[Statement]) -> Self {
        let mut counts = Self {
            kinds: BTreeMap::new(),
            texts: BTreeMap::new(),
        };
        for statement in statements {
            let kind = kind(statement);
            if kind == NOT_COUNTED {
                continue;
            }
            *counts.kinds.entry(kind).or_default() += 1;
            let shown: String = statement
                .text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let shown: String = shown.chars().take(110).collect();
            *counts
                .texts
                .entry(format!("{kind:<12} {shown}"))
                .or_default() += 1;
        }
        counts
    }

    fn total(&self) -> usize {
        self.kinds.values().sum()
    }

    pub fn within(&self, bounds: &Bounds) {
        let over: Vec<String> = self
            .kinds
            .iter()
            .filter(|(kind, count)| **count > bounds.get(*kind).copied().unwrap_or_default())
            .map(|(kind, count)| format!("{kind}: {count}"))
            .collect();
        assert!(
            over.is_empty(),
            "more statements than before: {over:?}\n{self}"
        );
    }
}

impl fmt::Display for Counts {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(out, "  total {} {:?}", self.total(), self.kinds)?;
        for (text, count) in &self.texts {
            writeln!(out, "  {count:>4} x {text}")?;
        }
        Ok(())
    }
}
