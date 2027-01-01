pub(crate) mod wire;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use acloud_base::is_own_path;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::FileAccess;
use crate::allowance::{Allowance, Spent};
use crate::work::{Effect, check_id, check_name};
use acloud_core::iam::PluginRules;
use acloud_rights::resources::Resources;
use acloud_rights::resources::{About, Audience, Declarations};
use acloud_rights::{
    Call as Invocation, Error as CapabilityError, Result as CapabilityResult, Rights,
};

const TEXTS: &str = "SELECT m.manifest_json -> 'notifications' -> $5
    FROM plugin_component_live_members m
    WHERE m.scope = $1 AND m.generation = $2 AND m.plugin_id = $3 AND m.digest = $4";

const MAX_RECIPIENTS: usize = 500;
const EVERYONE: &str = "everyone";
const FILE: &str = "files.entry";
const MAX_EVERYONE: usize = 5000;
const ENABLED: &str = "SELECT id FROM users WHERE NOT is_disabled ORDER BY id LIMIT $1";
const MAX_SUBJECTS: usize = 10;
const MAX_TITLE: usize = 300;
const MAX_PATH: usize = 400;
const MAX_ARGUMENTS: usize = 2048;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub kind: String,
    pub about: Vec<(String, String)>,
    pub path: String,
    pub arguments: BTreeMap<String, String>,
    pub key: Option<String>,
}

fn invalid(message: &str) -> CapabilityError {
    CapabilityError::Invalid(message.to_owned())
}

pub(crate) fn check_subjects(about: &[(String, String)]) -> CapabilityResult<()> {
    if about.is_empty() || about.len() > MAX_SUBJECTS {
        return Err(invalid("about names 1 to 10 things"));
    }
    about.iter().try_for_each(|(kind, id)| {
        check_name(kind)?;
        check_id(id)
    })
}

pub(crate) fn subjects(about: &[(String, String)]) -> Value {
    about
        .iter()
        .map(|(kind, id)| json!({"kind": kind, "id": id}))
        .collect()
}

pub(crate) fn app_path(plugin: &str, path: &str) -> CapabilityResult<String> {
    if !is_own_path(path) || path.len() > MAX_PATH {
        return Err(invalid("a path starts with one / and is short"));
    }
    Ok(format!("/apps/{plugin}{path}"))
}

fn filled(text: &str, arguments: &BTreeMap<String, String>) -> String {
    arguments
        .iter()
        .fold(text.to_owned(), |filled, (name, value)| {
            filled.replace(&format!("{{{name}}}"), value)
        })
        .chars()
        .take(MAX_TITLE)
        .collect()
}

#[derive(Clone)]
pub struct Notices {
    db: PgPool,
    files: FileAccess,
    allowance: Allowance,
}

impl Notices {
    pub(crate) fn new(files: FileAccess, rights: Rights, servers: Arc<AtomicUsize>) -> Self {
        Self {
            db: rights.db().clone(),
            allowance: Allowance::among(servers),
            files,
        }
    }

    async fn texts_of(
        &self,
        by: &Invocation,
        kind: &str,
    ) -> CapabilityResult<BTreeMap<String, String>> {
        let texts: Option<Option<Value>> = sqlx::query_scalar(TEXTS)
            .bind(&by.scope)
            .bind(by.generation)
            .bind(&by.plugin)
            .bind(&by.digest)
            .bind(kind)
            .fetch_optional(&self.db)
            .await?;
        texts
            .flatten()
            .and_then(|texts| serde_json::from_value(texts).ok())
            .filter(|texts: &BTreeMap<String, String>| !texts.is_empty())
            .ok_or_else(|| invalid("the manifest does not declare this notification"))
    }

    async fn asked(&self, recipients: &[String]) -> CapabilityResult<Vec<i64>> {
        if !recipients.iter().any(|id| id == EVERYONE) {
            return Ok(recipients.iter().filter_map(|id| id.parse().ok()).collect());
        }
        let past_the_cap = i64::try_from(MAX_EVERYONE + 1).unwrap_or(i64::MAX);
        let people: Vec<i64> = sqlx::query_scalar(ENABLED)
            .bind(past_the_cap)
            .fetch_all(&self.db)
            .await?;
        if people.len() > MAX_EVERYONE {
            return Err(CapabilityError::Limit(
                "everyone is more than 5000 people here".into(),
            ));
        }
        Ok(people)
    }

    async fn audience(
        &self,
        (seen, by): (&Resources, &Invocation),
        about: &[(String, String)],
        recipients: &[String],
    ) -> CapabilityResult<Vec<i64>> {
        let (files, things): (Vec<_>, Vec<_>) =
            about.iter().cloned().partition(|(kind, _)| kind == FILE);
        if !files.is_empty() && recipients.iter().any(|id| id == EVERYONE) {
            return Err(invalid("name the people who hear of a file"));
        }
        let mut people = self.asked(recipients).await?;
        if !things.is_empty() {
            people = self.seeing((seen, by), &things, &people).await?;
        }
        for (_, file) in &files {
            people = self.files.opening(by, file, &people).await?;
        }
        Ok(people)
    }

    async fn seeing(
        &self,
        (seen, by): (&Resources, &Invocation),
        about: &[(String, String)],
        asked: &[i64],
    ) -> CapabilityResult<Vec<i64>> {
        let rules = PluginRules::load(&self.db)
            .await
            .map_err(|_| CapabilityError::Unavailable)?;
        let audience = Audience {
            tenant: &by.tenant,
            plugin: &by.plugin,
            digest: Some(&by.digest),
        };
        seen.require_seen(by, about).await?;
        let mut reading = seen.reading(by, About::Noticed(about)).await?;
        let seeing = audience
            .who_sees(
                &mut reading,
                &rules,
                &mut Declarations::default(),
                about,
                asked,
            )
            .await?;
        Ok(seeing.into_iter().collect())
    }

    pub(crate) async fn noticed(
        &self,
        (seen, by): (&Resources, &Invocation),
        recipients: &[String],
        notice: &Notice,
    ) -> CapabilityResult<(u32, Effect)> {
        check_name(&notice.kind)?;
        check_subjects(&notice.about)?;
        notice.key.as_deref().map(check_id).transpose()?;
        if recipients.len() > MAX_RECIPIENTS {
            return Err(CapabilityError::Limit("at most 500 recipients".into()));
        }
        let size: usize = notice
            .arguments
            .iter()
            .map(|(k, v)| k.len() + v.len())
            .sum();
        if size > MAX_ARGUMENTS {
            return Err(CapabilityError::Limit("the arguments are too long".into()));
        }
        let href = app_path(&by.plugin, &notice.path)?;
        let titles: BTreeMap<String, String> = self
            .texts_of(by, &notice.kind)
            .await?
            .into_iter()
            .map(|(language, text)| (language, filled(&text, &notice.arguments)))
            .collect();
        let title = titles.get("en").or_else(|| titles.values().next());
        let people = self.audience((seen, by), &notice.about, recipients).await?;
        let reached = u32::try_from(people.len()).unwrap_or(u32::MAX);
        self.allowance.spend_many(by, Spent::Notice, reached)?;
        let named = About::Noticed(&notice.about);
        let told = seen.speakable_count(by, &people, named).await?;
        let count = u32::try_from(told).unwrap_or(u32::MAX);
        let payload = json!({
            "recipients": people, "kind": notice.kind, "title": title, "titles": titles,
            "href": href,
            "details": notice.arguments, "about": subjects(&notice.about),
        });
        let effect = Effect::new("notify", "notify", notice.key.clone(), payload);
        Ok((count, effect))
    }
}
