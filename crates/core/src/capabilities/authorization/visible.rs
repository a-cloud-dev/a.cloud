use std::collections::BTreeSet;

use serde_json::Value;
use sqlx::PgPool;

use crate::capabilities::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::collections::Kind;
use crate::iam::plugin::{Granted, Key, PluginRules};

const SEEN_BY: &str = include_str!("../../../sql/plugins/seen_by.sql");
const KEPT_BY: &str = include_str!("../../../sql/plugins/kept_by.sql");
const READERS: &str = include_str!("../../../sql/plugins/collection_readers.sql");

pub(crate) type Subject = (String, String);

#[derive(sqlx::FromRow)]
struct Seen {
    person: i64,
    groups: Vec<i64>,
    actions_of_kind: Value,
    #[sqlx(flatten)]
    granted: Granted,
}

#[derive(Default, sqlx::FromRow)]
struct Kept {
    is_declared: bool,
    has_collections: bool,
}

fn collection_kind(kind: &str) -> Option<Kind> {
    match kind {
        "calendar" => Some(Kind::Calendar),
        "address-book" => Some(Kind::AddressBook),
        _ => None,
    }
}

pub(crate) struct Audience<'a> {
    pub tenant: &'a str,
    pub plugin: &'a str,
}

impl Capabilities {
    pub(in crate::capabilities) async fn require_seen(
        &self,
        invocation: &Invocation,
        about: &[Subject],
    ) -> CapabilityResult<()> {
        let audience = Audience {
            tenant: &invocation.tenant,
            plugin: &invocation.plugin,
        };
        match audience.unknown_kind(&self.db, about).await? {
            None => Ok(()),
            Some(kind) => Err(CapabilityError::Invalid(format!(
                "nobody can see `{kind}`: declare the resource"
            ))),
        }
    }
}

impl Audience<'_> {
    pub(crate) async fn who_sees(
        &self,
        db: &PgPool,
        rules: &PluginRules,
        subjects: &[Subject],
        people: &[i64],
    ) -> Result<BTreeSet<i64>, sqlx::Error> {
        let mut remaining: BTreeSet<i64> = people.iter().copied().collect();
        if subjects.is_empty() {
            return Ok(BTreeSet::new());
        }
        for (kind, id) in subjects {
            let asked: Vec<i64> = remaining.iter().copied().collect();
            let readers = self
                .readers_of_collection(db, (kind, id), &asked, false)
                .await?;
            remaining = match readers {
                Some(readers) => readers,
                None => self.holders(db, rules, (kind, id), &asked).await?,
            };
        }
        Ok(remaining)
    }

    async fn unknown_kind(
        &self,
        db: &PgPool,
        subjects: &[Subject],
    ) -> Result<Option<String>, sqlx::Error> {
        let kinds: BTreeSet<&str> = subjects.iter().map(|(kind, _)| kind.as_str()).collect();
        for kind in kinds {
            if collection_kind(kind).is_none() && !self.kept(db, kind).await?.is_declared {
                return Ok(Some(kind.to_owned()));
            }
        }
        Ok(None)
    }

    pub(super) async fn readers_of_collection(
        &self,
        db: &PgPool,
        (kind, id): (&str, &str),
        people: &[i64],
        includes_busy: bool,
    ) -> Result<Option<BTreeSet<i64>>, sqlx::Error> {
        let Some(collection) = collection_kind(kind) else {
            return Ok(None);
        };
        let kept = self.kept(db, kind).await?;
        if kept.is_declared {
            return Ok(None);
        }
        let (true, Ok(number)) = (kept.has_collections, id.parse::<i64>()) else {
            return Ok(Some(BTreeSet::new()));
        };
        let readers: Vec<i64> = sqlx::query_scalar(READERS)
            .bind(number)
            .bind(collection.as_str())
            .bind(people)
            .bind(includes_busy)
            .fetch_all(db)
            .await?;
        Ok(Some(readers.into_iter().collect()))
    }

    async fn kept(&self, db: &PgPool, kind: &str) -> Result<Kept, sqlx::Error> {
        let kept = sqlx::query_as(KEPT_BY)
            .bind(self.plugin)
            .bind(kind)
            .fetch_optional(db)
            .await?;
        Ok(kept.unwrap_or_default())
    }

    async fn holders(
        &self,
        db: &PgPool,
        rules: &PluginRules,
        (kind, id): (&str, &str),
        people: &[i64],
    ) -> Result<BTreeSet<i64>, sqlx::Error> {
        let found: Vec<Seen> = sqlx::query_as(SEEN_BY)
            .bind(self.tenant)
            .bind(self.plugin)
            .bind(kind)
            .bind(id)
            .bind(people)
            .fetch_all(db)
            .await?;
        Ok(found
            .iter()
            .filter(|seen| self.holds_one(rules, kind, seen))
            .map(|seen| seen.person)
            .collect())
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
