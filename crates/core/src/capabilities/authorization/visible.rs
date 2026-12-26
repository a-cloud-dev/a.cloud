use super::Resources;
use std::collections::hash_map;
use std::collections::{BTreeSet, HashMap, HashSet};

use sqlx::{PgConnection, PgPool};

use crate::capabilities::{CapabilityError, CapabilityResult, Invocation};
use crate::iam::plugin::{Granted, Key, PluginKind, PluginRules, Shown, declared_kinds};

const SEEN_BY: &str = include_str!("../../../sql/plugins/seen_by.sql");

pub(crate) type Subject = (String, String);

#[derive(Clone, PartialEq, Eq, Hash, sqlx::FromRow)]
struct About {
    tenant: String,
    plugin: String,
    kind: String,
    id: String,
}

#[derive(sqlx::FromRow)]
struct Seen {
    #[sqlx(flatten)]
    about: About,
    person: i64,
    groups: Vec<i64>,
    #[sqlx(flatten)]
    granted: Granted,
}

pub(crate) struct Entry {
    pub id: i64,
    pub tenant: String,
    pub plugin: String,
    pub subjects: Vec<Subject>,
}

impl Entry {
    fn about(&self, (kind, id): &Subject) -> About {
        About {
            tenant: self.tenant.clone(),
            plugin: self.plugin.clone(),
            kind: kind.clone(),
            id: id.clone(),
        }
    }
}

async fn seen_by(
    db: &mut PgConnection,
    asked: &[About],
    people: &[i64],
) -> Result<Vec<Seen>, sqlx::Error> {
    let each = |part: fn(&About) -> &str| asked.iter().map(part).collect::<Vec<_>>();
    sqlx::query_as(SEEN_BY)
        .bind(each(|one| &one.tenant))
        .bind(each(|one| &one.plugin))
        .bind(each(|one| &one.kind))
        .bind(each(|one| &one.id))
        .bind(people)
        .fetch_all(db)
        .await
}

pub(crate) async fn entries_seen(
    db: &mut PgConnection,
    rules: &PluginRules,
    entries: &[Entry],
    person: i64,
) -> Result<HashSet<i64>, sqlx::Error> {
    let asked: Vec<About> = entries
        .iter()
        .flat_map(|entry| entry.subjects.iter().map(|subject| entry.about(subject)))
        .collect();
    let found = seen_by(&mut *db, &asked, &[person]).await?;
    let held: HashMap<&About, &Seen> = found.iter().map(|seen| (&seen.about, seen)).collect();
    let mut declarations = Declarations::default();
    let mut visible = HashSet::new();
    for entry in entries {
        let audience = Audience {
            tenant: &entry.tenant,
            plugin: &entry.plugin,
            digest: None,
        };
        let mut is_seen = !entry.subjects.is_empty();
        for subject in &entry.subjects {
            let declared = declarations.of(&mut *db, &audience, &subject.0).await?;
            let seen = held.get(&entry.about(subject));
            is_seen &= declared
                .zip(seen)
                .is_some_and(|(declared, seen)| audience.sees(rules, declared, seen));
        }
        if is_seen {
            visible.insert(entry.id);
        }
    }
    Ok(visible)
}

pub(crate) struct Audience<'a> {
    pub tenant: &'a str,
    pub plugin: &'a str,
    pub digest: Option<&'a str>,
}

type Question = (String, String, Option<String>, String);

#[derive(Default)]
pub(crate) struct Declarations(HashMap<Question, Option<PluginKind>>);

impl Declarations {
    async fn of(
        &mut self,
        db: &mut PgConnection,
        audience: &Audience<'_>,
        kind: &str,
    ) -> Result<Option<&PluginKind>, sqlx::Error> {
        let question = (
            audience.tenant.to_owned(),
            audience.plugin.to_owned(),
            audience.digest.map(str::to_owned),
            kind.to_owned(),
        );
        let known = match self.0.entry(question) {
            hash_map::Entry::Occupied(known) => known.into_mut(),
            hash_map::Entry::Vacant(open) => {
                let shown = Shown {
                    tenant: audience.tenant,
                    plugin: audience.plugin,
                    kind,
                    digest: audience.digest,
                };
                open.insert(shown.declared(db).await?)
            }
        };
        Ok(known.as_ref())
    }
}

impl Resources {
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
        db: &mut PgConnection,
        rules: &PluginRules,
        declarations: &mut Declarations,
        subjects: &[Subject],
        people: &[i64],
    ) -> Result<BTreeSet<i64>, sqlx::Error> {
        let mut remaining: BTreeSet<i64> = people.iter().copied().collect();
        if subjects.is_empty() {
            return Ok(BTreeSet::new());
        }
        for (kind, id) in subjects {
            let Some(declared) = declarations.of(&mut *db, self, kind).await? else {
                return Ok(BTreeSet::new());
            };
            let asked: Vec<i64> = remaining.iter().copied().collect();
            remaining = self
                .holders(&mut *db, rules, (declared, id), &asked)
                .await?;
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
        db: &mut PgConnection,
        rules: &PluginRules,
        (declared, id): (&PluginKind, &str),
        people: &[i64],
    ) -> Result<BTreeSet<i64>, sqlx::Error> {
        let about = About {
            tenant: self.tenant.to_owned(),
            plugin: self.plugin.to_owned(),
            kind: declared.kind.clone(),
            id: id.to_owned(),
        };
        Ok(seen_by(db, &[about], people)
            .await?
            .iter()
            .filter(|seen| self.sees(rules, declared, seen))
            .map(|seen| seen.person)
            .collect())
    }

    fn sees(&self, rules: &PluginRules, declared: &PluginKind, seen: &Seen) -> bool {
        let key = Key {
            number: seen.granted.number,
            plugin: self.plugin,
            kind: &declared.kind,
        };
        let lens = rules.lens(seen.person, &seen.groups);
        let sees = declared.sees.as_deref();
        sees.is_some_and(|action| lens.holds(key, declared.shows(), &seen.granted, action))
    }
}
