use std::collections::BTreeSet;

use sqlx::PgPool;

use crate::capabilities::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::iam::plugin::{Granted, Key, PluginRules, declared_kinds, kind_of};

const SEEN_BY: &str = include_str!("../../../sql/plugins/seen_by.sql");

pub(crate) type Subject = (String, String);

#[derive(sqlx::FromRow)]
struct Seen {
    person: i64,
    groups: Vec<i64>,
    #[sqlx(flatten)]
    granted: Granted,
}

pub(crate) struct Audience<'a> {
    pub tenant: &'a str,
    pub plugin: &'a str,
    pub digest: Option<&'a str>,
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
            digest: Some(&invocation.digest),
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
            remaining = self.holders(db, rules, (kind, id), &asked).await?;
        }
        Ok(remaining)
    }

    async fn unknown_kind(
        &self,
        db: &PgPool,
        subjects: &[Subject],
    ) -> Result<Option<String>, sqlx::Error> {
        let digest = self.digest.unwrap_or_default();
        let declared = declared_kinds(db, self.plugin, digest).await?;
        let is_unknown = |kind: &&str| !declared.iter().any(|found| found.kind == *kind);
        let mut kinds = subjects.iter().map(|(kind, _)| kind.as_str());
        Ok(kinds.find(is_unknown).map(str::to_owned))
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
            .bind(self.digest)
            .fetch_all(db)
            .await?;
        Ok(found
            .iter()
            .filter(|seen| self.sees(rules, kind, seen))
            .map(|seen| seen.person)
            .collect())
    }

    fn sees(&self, rules: &PluginRules, kind: &str, seen: &Seen) -> bool {
        let key = Key {
            number: seen.granted.number,
            plugin: self.plugin,
            kind,
        };
        let lens = rules.lens(seen.person, &seen.groups);
        kind_of(self.plugin, seen.granted.declared.as_ref()).is_some_and(|declared| {
            let sees = declared.sees.as_deref();
            sees.is_some_and(|action| lens.holds(key, declared.shows(), &seen.granted, action))
        })
    }
}
