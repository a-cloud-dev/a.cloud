use std::collections::BTreeMap;

use acloud_base::audit::{Event, Outcome, record};
use acloud_base::secret::unix_now;
use acloud_base::{ADMINISTER, Ctx, Error, Result, Tx, set_settings, settings};
use sqlx::PgConnection;

use crate::Kind;

const KEY_ENABLED: &str = "search.embeddings.enabled";
const KEY_REMOTE: &str = "search.embeddings.remote";
const KEY_ENDPOINT: &str = "search.embeddings.endpoint";
const KEY_MODEL: &str = "search.embeddings.model";
const KEY_RERANK: &str = "search.rerank.enabled";
const KEY_KINDS: &str = "search.embeddings.kinds";
const KEY_CONFIRMED: &str = "search.embeddings.confirmed";
const KEYS: [&str; 7] = [
    KEY_ENABLED,
    KEY_REMOTE,
    KEY_ENDPOINT,
    KEY_MODEL,
    KEY_RERANK,
    KEY_KINDS,
    KEY_CONFIRMED,
];
const PRIVATE_KINDS: [Kind; 1] = [Kind::Plugin];
pub const DEFAULT_MODEL: &str = "granite-embedding-97m-multilingual-r2";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbeddingSettings {
    pub enabled: bool,
    pub remote: bool,
    pub endpoint: String,
    pub model: String,
    pub rerank: bool,
    pub confirmed_by: Option<i64>,
    pub kinds: Vec<Kind>,
}

#[derive(Clone, Debug, Default)]
pub struct EmbeddingChange {
    pub enabled: bool,
    pub remote: bool,
    pub endpoint: String,
    pub model: String,
    pub rerank: bool,
    pub confirm_remote: bool,
    pub kinds: Option<Vec<Kind>>,
}

impl EmbeddingSettings {
    pub fn allows(&self, kind: Kind) -> bool {
        self.enabled && self.may_leave(kind)
    }

    pub fn allows_rerank(&self, kind: Kind) -> bool {
        self.rerank && self.may_leave(kind)
    }

    fn may_leave(&self, kind: Kind) -> bool {
        kind.is_indexed() && (!self.remote || self.kinds.contains(&kind))
    }
}

impl EmbeddingChange {
    const fn is_sent_out(&self) -> bool {
        self.enabled && self.remote
    }

    fn check(&self) -> Result<()> {
        if self.is_sent_out() && self.endpoint.trim().is_empty() {
            return Err(Error::invalid("endpoint", "an endpoint is required"));
        }
        if self.is_sent_out() && !self.endpoint.trim().starts_with("https://") {
            return Err(Error::invalid("endpoint", "an https endpoint is required"));
        }
        if self.is_sent_out() && !self.confirm_remote {
            return Err(Error::invalid(
                "confirm",
                "sending the text of indexed content to an external endpoint must be confirmed",
            ));
        }
        Ok(())
    }

    fn kind_names(&self) -> String {
        let kinds = self.kinds.clone().unwrap_or_else(default_kinds);
        let names: Vec<&str> = kinds.into_iter().map(Kind::name).collect();
        names.join(",")
    }

    fn details(&self) -> BTreeMap<String, String> {
        [
            ("enabled", self.enabled.to_string()),
            ("remote", self.remote.to_string()),
            ("endpoint", self.endpoint.trim().to_owned()),
            ("model", self.model.trim().to_owned()),
            ("rerank", self.rerank.to_string()),
            ("kinds", self.kind_names()),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
    }
}

fn default_kinds() -> Vec<Kind> {
    Kind::ALL
        .into_iter()
        .filter(|kind| kind.is_indexed() && !PRIVATE_KINDS.contains(kind))
        .collect()
}

fn parse_kinds(text: &str) -> Vec<Kind> {
    text.split(',').filter_map(Kind::parse).collect()
}

const fn flag(is_on: bool) -> Option<&'static str> {
    Some(if is_on { "1" } else { "0" })
}

pub async fn embeddings(c: &mut PgConnection) -> Result<EmbeddingSettings> {
    let stored = settings(c, &KEYS).await?;
    let text = |key: &str| stored.get(key).map(String::as_str).unwrap_or_default();
    Ok(EmbeddingSettings {
        enabled: text(KEY_ENABLED) == "1",
        remote: text(KEY_REMOTE) == "1",
        endpoint: text(KEY_ENDPOINT).to_owned(),
        model: match text(KEY_MODEL) {
            "" => DEFAULT_MODEL.to_owned(),
            model => model.to_owned(),
        },
        rerank: text(KEY_RERANK) == "1",
        confirmed_by: text(KEY_CONFIRMED)
            .split(':')
            .next()
            .and_then(|id| id.parse().ok()),
        kinds: stored
            .get(KEY_KINDS)
            .map_or_else(default_kinds, |names| parse_kinds(names)),
    })
}

pub async fn configure(
    tx: &mut Tx,
    ctx: &Ctx<'_>,
    (address, agent): (&str, &str),
    change: &EmbeddingChange,
) -> Result<EmbeddingSettings> {
    let admin = ctx.require_person()?;
    ctx.require(tx.conn().await?, ADMINISTER).await?;
    change.check()?;
    let kinds = change.kind_names();
    let confirmed = format!("{admin}:{}", unix_now());
    let mut writes = vec![
        (KEY_ENABLED, flag(change.enabled)),
        (KEY_REMOTE, flag(change.remote)),
        (KEY_ENDPOINT, Some(change.endpoint.trim())),
        (KEY_MODEL, Some(change.model.trim())),
        (KEY_RERANK, flag(change.rerank)),
        (KEY_KINDS, Some(&kinds)),
    ];
    if change.is_sent_out() {
        writes.push((KEY_CONFIRMED, Some(&confirmed)));
    }
    set_settings(tx, &writes).await?;
    let event = Event::new(Some(admin), "search.embeddings.configure", Outcome::Ok)
        .about("search", "embeddings", "")
        .sent_from(address, agent)
        .with(change.details());
    record(tx, &[event]).await?;
    embeddings(tx.conn().await?).await
}
