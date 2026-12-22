use std::collections::BTreeSet;

use serde_json::Value;
use sqlx::PgPool;

use crate::iam::plugin::{Granted, Key, PluginRules};

const SEEN_BY: &str = include_str!("../../../sql/plugins/seen_by.sql");

#[derive(sqlx::FromRow)]
struct Seen {
    person: i64,
    groups: Vec<i64>,
    actions_of_kind: Value,
    #[sqlx(flatten)]
    granted: Granted,
}

pub(crate) struct Audience<'a> {
    pub tenant: &'a str,
    pub plugin: &'a str,
}

impl Audience<'_> {
    pub(crate) async fn who_sees(
        &self,
        db: &PgPool,
        rules: &PluginRules,
        subjects: &[(String, String)],
        people: &[i64],
    ) -> Result<BTreeSet<i64>, sqlx::Error> {
        let mut remaining: BTreeSet<i64> = people.iter().copied().collect();
        if subjects.is_empty() {
            return Ok(BTreeSet::new());
        }
        for (kind, id) in subjects {
            let asked: Vec<i64> = remaining.iter().copied().collect();
            let found: Vec<Seen> = sqlx::query_as(SEEN_BY)
                .bind(self.tenant)
                .bind(self.plugin)
                .bind(kind)
                .bind(id)
                .bind(asked)
                .fetch_all(db)
                .await?;
            remaining = found
                .iter()
                .filter(|seen| self.holds_one(rules, kind, seen))
                .map(|seen| seen.person)
                .collect();
        }
        Ok(remaining)
    }

    fn holds_one(&self, rules: &PluginRules, kind: &str, seen: &Seen) -> bool {
        let key = Key {
            number: seen.granted.number,
            plugin: self.plugin,
            kind,
        };
        let lens = rules.lens(seen.person, &seen.groups);
        seen.actions_of_kind
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(|action| lens.permits(key, action, seen.granted.has(action)))
    }
}
