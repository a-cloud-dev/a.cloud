use std::collections::HashMap;
use std::sync::Arc;

use acloud_base::audit::{Outcome, record};
use acloud_base::passwords::minimum_length;
use acloud_base::rights::{Kept, Proof, advance};
use acloud_base::{Db, Tx, set_settings, settings};
use acloud_files::shares::LinkPolicy;
use acloud_people::position::OWN_POSITION;
use sqlx::PgPool;

use crate::home::THEME_OF_THE_DEVICE;
use crate::iam::catalogue::SHARE_LINK;
use crate::iam::{By, Condition, Effect, Iam, RuleFields};
use crate::secret::unix_now;
use crate::{Error, Result};

pub const LANGUAGES: [&str; 2] = ["en", "de"];
pub const MAX_LOGO_BYTES: usize = 256 * 1024;
const MAX_EXPIRY_DAYS: i64 = 3650;
const MAX_NAME_CHARS: usize = 60;
const LINKS_OFF_RULE: &str = "External sharing is off";

const NAME: &str = "instance.name";
const LANGUAGE: &str = "instance.language";
const START_PAGE: &str = "instance.start_page";
const NEXTCLOUD_CLIENTS: &str = "instance.nextcloud_clients";
const LOGO: &str = "logo.version";
const THEME: &str = "person.theme";
const READ: &str = "SELECT key, value FROM settings WHERE key = ANY($1)
    UNION ALL SELECT $2, updated_at::text FROM instance_logo WHERE id = 1
    UNION ALL SELECT $3, value FROM user_preferences WHERE user_id = $4 AND key = 'theme'";

#[derive(Clone)]
pub struct Instance {
    db: PgPool,
    iam: Iam,
    nextcloud_clients: Kept<bool>,
    password_minimum: Kept<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstanceSettings {
    pub name: String,
    pub language: String,
    pub start_page: String,
    pub links_enabled: bool,
    pub link_expiry_days: i64,
    pub link_password_required: bool,
    pub nextcloud_clients: bool,
    pub own_position: bool,
    pub logo_version: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub instance: InstanceSettings,
    pub theme: String,
    pub setting: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstanceChange {
    pub name: String,
    pub language: String,
    pub start_page: String,
    pub links_enabled: bool,
    pub link_expiry_days: i64,
    pub link_password_required: bool,
    pub nextcloud_clients: bool,
    pub own_position: bool,
}

fn serves_nextcloud(stored: Option<&str>) -> bool {
    stored != Some("false")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Logo {
    pub mime: String,
    pub bytes: Vec<u8>,
    pub version: i64,
}

async fn stored_switch(tx: &mut Tx) -> Result<bool> {
    let stored = settings(tx.conn().await?, &[NEXTCLOUD_CLIENTS]).await?;
    Ok(serves_nextcloud(
        stored.get(NEXTCLOUD_CLIENTS).map(String::as_str),
    ))
}

async fn recorded(tx: &mut Tx, by: &By<'_>, action: &str, label: &str) -> Result<()> {
    let event = by.event(action, Outcome::Ok).about("instance", "", label);
    record(tx, &[event]).await
}

fn links_off() -> RuleFields {
    RuleFields {
        name: LINKS_OFF_RULE.to_owned(),
        description: "Set on the Settings page: nobody may create links that anyone with the address can open.".to_owned(),
        effect: Effect::Deny,
        actions: vec![SHARE_LINK.to_owned()],
        principal: None,
        scope: None,
        condition: Condition::Always,
        enabled: true,
    }
}

impl InstanceSettings {
    fn of(stored: &HashMap<String, String>) -> Self {
        let links = LinkPolicy::of(stored);
        let kept = |key: &str| stored.get(key).map(String::as_str);
        let value = |key: &str, default: &str| kept(key).unwrap_or(default).to_owned();
        Self {
            name: value(NAME, "a.cloud"),
            language: value(LANGUAGE, "en"),
            start_page: value(START_PAGE, "home"),
            links_enabled: links.is_on,
            link_expiry_days: links.days.unwrap_or(0),
            link_password_required: links.needs_password,
            nextcloud_clients: serves_nextcloud(kept(NEXTCLOUD_CLIENTS)),
            own_position: kept(OWN_POSITION) == Some("true"),
            logo_version: kept(LOGO).and_then(|version| version.parse().ok()),
        }
    }
}

impl Instance {
    pub(crate) fn new(db: PgPool, iam: Iam, proof: Proof) -> Self {
        Self {
            db,
            iam,
            nextcloud_clients: Kept::under(proof.clone()),
            password_minimum: Kept::under(proof),
        }
    }

    pub async fn read(&self) -> Result<InstanceSettings> {
        Ok(self.start(None, NAME).await?.instance)
    }

    pub async fn start(&self, person: Option<i64>, setting: &str) -> Result<Start> {
        let keys = [
            setting,
            NAME,
            LANGUAGE,
            START_PAGE,
            LinkPolicy::ON,
            LinkPolicy::DAYS,
            LinkPolicy::PASSWORD,
            NEXTCLOUD_CLIENTS,
            OWN_POSITION,
        ];
        let stored: Vec<(String, String)> = sqlx::query_as(READ)
            .bind(&keys[..])
            .bind(LOGO)
            .bind(THEME)
            .bind(person)
            .fetch_all(&self.db)
            .await?;
        let stored: HashMap<String, String> = stored.into_iter().collect();
        Ok(Start {
            instance: InstanceSettings::of(&stored),
            theme: stored
                .get(THEME)
                .map_or(THEME_OF_THE_DEVICE, String::as_str)
                .to_owned(),
            setting: stored.get(setting).cloned(),
        })
    }

    pub async fn update(&self, by: &By<'_>, change: &InstanceChange) -> Result<InstanceSettings> {
        self.iam.manager(by).await?;
        let name = change.name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
            return Err(Error::invalid("name", "use 1 to 60 characters"));
        }
        if !LANGUAGES.contains(&change.language.as_str()) {
            return Err(Error::invalid("language", "unknown language"));
        }
        if !["home", "files"].contains(&change.start_page.as_str()) {
            return Err(Error::invalid("startPage", "use home or files"));
        }
        if !(0..=MAX_EXPIRY_DAYS).contains(&change.link_expiry_days) {
            return Err(Error::invalid("linkExpiryDays", "use 0 to 3650 days"));
        }
        let expiry = change.link_expiry_days.to_string();
        let flag = |on: bool| Some(if on { "true" } else { "false" });
        let writes = [
            (NAME, Some(name)),
            (LANGUAGE, Some(change.language.as_str())),
            (START_PAGE, Some(change.start_page.as_str())),
            (LinkPolicy::ON, flag(change.links_enabled)),
            (LinkPolicy::DAYS, Some(expiry.as_str())),
            (LinkPolicy::PASSWORD, flag(change.link_password_required)),
            (NEXTCLOUD_CLIENTS, flag(change.nextcloud_clients)),
            (OWN_POSITION, flag(change.own_position)),
        ];
        let mut tx = Db::new(self.db.clone()).begin();
        self.apply_links_rule(&mut tx, by, change.links_enabled)
            .await?;
        let was_serving = stored_switch(&mut tx).await?;
        set_settings(&mut tx, &writes).await?;
        if was_serving != change.nextcloud_clients {
            advance(tx.conn().await?).await?;
        }
        recorded(&mut tx, by, "instance.settings.update", name).await?;
        tx.commit().await?;
        self.nextcloud_clients.forget();
        self.iam.invalidate();
        self.read().await
    }

    pub async fn nextcloud_clients(&self) -> Result<bool> {
        if let Some(kept) = self.nextcloud_clients.current() {
            return Ok(*kept);
        }
        let asked = self.nextcloud_clients.moment();
        let fresh = Arc::new(stored_switch(&mut Db::new(self.db.clone()).begin()).await?);
        self.nextcloud_clients.keep(asked, &fresh);
        Ok(*fresh)
    }

    pub async fn password_minimum(&self) -> Result<usize> {
        if let Some(kept) = self.password_minimum.current() {
            return Ok(*kept);
        }
        let asked = self.password_minimum.moment();
        let fresh = Arc::new(minimum_length(&mut *self.db.acquire().await?).await?);
        self.password_minimum.keep(asked, &fresh);
        Ok(*fresh)
    }

    async fn apply_links_rule(&self, tx: &mut Tx, by: &By<'_>, links_enabled: bool) -> Result<()> {
        let rules = self.iam.list_rules(by).await?;
        let existing: Vec<i64> = rules
            .iter()
            .filter(|rule| rule.builtin.is_none() && rule.name == LINKS_OFF_RULE)
            .map(|rule| rule.id)
            .collect();
        match (links_enabled, existing.is_empty()) {
            (true, false) => self.iam.drop_rules(tx, by, &existing).await?,
            (false, true) => {
                self.iam.add_rule(tx, by, &links_off()).await?;
            }
            _ => {}
        }
        Ok(())
    }

    pub async fn logo(&self) -> Result<Option<Logo>> {
        let found: Option<(String, Vec<u8>, i64)> =
            sqlx::query_as("SELECT mime, bytes, updated_at FROM instance_logo WHERE id = 1")
                .fetch_optional(&self.db)
                .await?;
        Ok(found.map(|(mime, bytes, version)| Logo {
            mime,
            bytes,
            version,
        }))
    }

    pub async fn set_logo(&self, by: &By<'_>, mime: &str, bytes: &[u8]) -> Result<()> {
        self.iam.manager(by).await?;
        if bytes.is_empty() || bytes.len() > MAX_LOGO_BYTES {
            return Err(Error::invalid(
                "logo",
                "the logo must be smaller than 256 KB",
            ));
        }
        let mut tx = Db::new(self.db.clone()).begin();
        sqlx::query(
            "INSERT INTO instance_logo (id, mime, bytes, updated_at) VALUES (1, $1, $2, $3)
             ON CONFLICT (id) DO UPDATE SET mime = excluded.mime, bytes = excluded.bytes, updated_at = excluded.updated_at",
        )
        .bind(mime)
        .bind(bytes)
        .bind(unix_now())
        .execute(tx.conn().await?)
        .await?;
        recorded(&mut tx, by, "instance.logo.set", "logo").await?;
        tx.commit().await
    }

    pub async fn remove_logo(&self, by: &By<'_>) -> Result<()> {
        self.iam.manager(by).await?;
        let mut tx = Db::new(self.db.clone()).begin();
        sqlx::query("DELETE FROM instance_logo WHERE id = 1")
            .execute(tx.conn().await?)
            .await?;
        recorded(&mut tx, by, "instance.logo.remove", "logo").await?;
        tx.commit().await
    }
}
