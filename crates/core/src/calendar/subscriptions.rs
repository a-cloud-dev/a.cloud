use std::collections::HashMap;

use super::feed::{self, Entry};
use super::mask::{Visibility, mask, visibility};
use super::service::Calendars;
use crate::collections::{Action, Kind, MAX_COLLECTIONS, NewCollection, Op};
use crate::files::Condition;
use crate::secret::{random_token, unix_now};
use crate::{Error, Result};

pub const MAX_SUBSCRIPTIONS: i64 = 20;
pub const DEFAULT_REFRESH_SECONDS: i64 = 6 * 3600;
pub const MIN_REFRESH_SECONDS: i64 = 900;
pub const MAX_REFRESH_SECONDS: i64 = 604_800;
pub const RETRY_SECONDS: i64 = 3600;
const MAX_URL_BYTES: usize = 2048;
const CHUNK: usize = 400;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Subscription {
    pub collection_id: i64,
    pub url: String,
    pub refresh_seconds: i32,
    pub last_fetched_at: Option<i64>,
    pub next_fetch_at: i64,
    pub last_error: String,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Due {
    pub collection_id: i64,
    pub owner_id: i64,
    pub uri: String,
    pub url: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub skipped: usize,
}

pub fn normalize_url(raw: &str) -> Result<String> {
    let text = raw.trim();
    let lowered = text.to_ascii_lowercase();
    let url = if lowered.starts_with("webcal://") {
        format!("https://{}", &text["webcal://".len()..])
    } else if lowered.starts_with("webcals://") {
        format!("https://{}", &text["webcals://".len()..])
    } else {
        text.to_owned()
    };
    let lowered = url.to_ascii_lowercase();
    let is_web = lowered.starts_with("https://") || lowered.starts_with("http://");
    if url.len() > MAX_URL_BYTES || !is_web || url.chars().any(char::is_control) {
        return Err(Error::invalid("url", "use an https:// address"));
    }
    Ok(url)
}

fn check_refresh(seconds: Option<i64>) -> Result<i32> {
    let wanted = seconds.unwrap_or(DEFAULT_REFRESH_SECONDS);
    if !(MIN_REFRESH_SECONDS..=MAX_REFRESH_SECONDS).contains(&wanted) {
        return Err(Error::invalid(
            "refreshSeconds",
            "between 15 minutes and 7 days",
        ));
    }
    i32::try_from(wanted).map_err(|_| Error::invalid("refreshSeconds", "too large"))
}

impl Calendars {
    pub async fn set_refresh(&self, user: i64, home: &str, seconds: i64) -> Result<()> {
        let refresh = check_refresh(Some(seconds))?;
        let due = self.subscription_of(user, home).await?;
        sqlx::query(
            "UPDATE calendar_subscriptions SET refresh_seconds = $2 WHERE collection_id = $1",
        )
        .bind(due.collection_id)
        .bind(refresh)
        .execute(self.collections.pool())
        .await?;
        Ok(())
    }

    pub async fn subscription(&self, collection_id: i64) -> Result<Option<Subscription>> {
        Ok(sqlx::query_as(
            "SELECT collection_id, url, refresh_seconds, last_fetched_at, next_fetch_at, last_error \
             FROM calendar_subscriptions WHERE collection_id = $1",
        )
        .bind(collection_id)
        .fetch_optional(self.collections.pool())
        .await?)
    }

    pub(super) async fn is_subscription(&self, owner: i64, uri: &str) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM calendar_subscriptions s \
             JOIN dav_collections c ON c.id = s.collection_id \
             WHERE c.owner_id = $1 AND c.kind = 'calendar' AND c.uri = $2)",
        )
        .bind(owner)
        .bind(uri)
        .fetch_one(self.collections.pool())
        .await?)
    }

    pub(super) async fn subscriptions_of(
        &self,
        collection_ids: &[i64],
    ) -> Result<HashMap<i64, Subscription>> {
        let found: Vec<Subscription> = sqlx::query_as(
            "SELECT collection_id, url, refresh_seconds, last_fetched_at, next_fetch_at, last_error \
             FROM calendar_subscriptions WHERE collection_id = ANY($1)",
        )
        .bind(collection_ids)
        .fetch_all(self.collections.pool())
        .await?;
        Ok(found
            .into_iter()
            .map(|item| (item.collection_id, item))
            .collect())
    }

    pub async fn subscribe(
        &self,
        user: i64,
        name: &str,
        color: &str,
        url: &str,
        refresh_seconds: Option<i64>,
    ) -> Result<(crate::collections::Collection, Due)> {
        super::checks::check_calendar(Some(name), Some(color), None)?;
        let url = normalize_url(url)?;
        let refresh = check_refresh(refresh_seconds)?;
        let held: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM calendar_subscriptions s \
             JOIN dav_collections c ON c.id = s.collection_id WHERE c.owner_id = $1",
        )
        .bind(user)
        .fetch_one(self.collections.pool())
        .await?;
        if held >= MAX_SUBSCRIPTIONS || held >= MAX_COLLECTIONS {
            return Err(Error::QuotaExceeded);
        }
        let new = NewCollection {
            uri: random_token(12).to_lowercase(),
            display_name: name.to_owned(),
            description: String::new(),
            color: color.to_owned(),
            timezone: String::new(),
            components: vec!["VEVENT".to_owned()],
        };
        let collection = self.collections.create(user, Kind::Calendar, new).await?;
        sqlx::query(
            "INSERT INTO calendar_subscriptions (collection_id, url, refresh_seconds, next_fetch_at) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(collection.id)
        .bind(&url)
        .bind(refresh)
        .bind(unix_now())
        .execute(self.collections.pool())
        .await?;
        let due = Due {
            collection_id: collection.id,
            owner_id: user,
            uri: collection.uri.clone(),
            url,
        };
        Ok((collection, due))
    }

    pub async fn due_subscriptions(&self, limit: i64) -> Result<Vec<Due>> {
        Ok(sqlx::query_as(
            "SELECT s.collection_id, c.owner_id, c.uri, s.url FROM calendar_subscriptions s \
             JOIN dav_collections c ON c.id = s.collection_id \
             WHERE s.next_fetch_at <= $1 ORDER BY s.next_fetch_at LIMIT $2",
        )
        .bind(unix_now())
        .bind(limit)
        .fetch_all(self.collections.pool())
        .await?)
    }

    pub async fn subscription_of(&self, user: i64, home: &str) -> Result<Due> {
        let target = self.target(user, home).await?;
        if target.owner != user {
            return Err(Error::Forbidden);
        }
        sqlx::query_as(
            "SELECT s.collection_id, c.owner_id, c.uri, s.url FROM calendar_subscriptions s \
             JOIN dav_collections c ON c.id = s.collection_id \
             WHERE c.owner_id = $1 AND c.kind = 'calendar' AND c.uri = $2",
        )
        .bind(user)
        .bind(&target.uri)
        .fetch_optional(self.collections.pool())
        .await?
        .ok_or(Error::NotFound)
    }

    pub async fn record_feed_failure(&self, due: &Due, message: &str) -> Result<()> {
        sqlx::query(
            "UPDATE calendar_subscriptions SET last_error = $2, next_fetch_at = $3 WHERE collection_id = $1",
        )
        .bind(due.collection_id)
        .bind(message.chars().take(300).collect::<String>())
        .bind(unix_now() + RETRY_SECONDS)
        .execute(self.collections.pool())
        .await?;
        Ok(())
    }

    pub async fn apply_feed(&self, due: &Due, text: &str) -> Result<Imported> {
        let split = feed::split(text)?;
        let report = self
            .write_entries(due.owner_id, &due.uri, &split.objects, true)
            .await?;
        let now = unix_now();
        sqlx::query(
            "UPDATE calendar_subscriptions SET last_fetched_at = $2, last_error = '', \
             next_fetch_at = $2 + refresh_seconds WHERE collection_id = $1",
        )
        .bind(due.collection_id)
        .bind(now)
        .execute(self.collections.pool())
        .await?;
        Ok(Imported {
            skipped: split.skipped,
            ..report
        })
    }

    pub async fn import_ics(&self, user: i64, home: &str, text: &str) -> Result<Imported> {
        let target = self.target(user, home).await?;
        target.require_write()?;
        let split = feed::split(text)?;
        let report = self
            .write_entries(target.owner, &target.uri, &split.objects, false)
            .await?;
        Ok(Imported {
            skipped: split.skipped,
            ..report
        })
    }

    pub async fn export_ics(&self, user: i64, home: &str) -> Result<String> {
        let target = self.target(user, home).await?;
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT o.data, o.class FROM dav_objects o JOIN dav_collections c ON c.id = o.collection_id \
             WHERE c.owner_id = $1 AND c.kind = 'calendar' AND c.uri = $2 ORDER BY o.uri",
        )
        .bind(target.owner)
        .bind(&target.uri)
        .fetch_all(self.collections.pool())
        .await?;
        let mut parts = Vec::new();
        for (data, class) in rows {
            let Ok(root) = acloud_ical::parse(&data) else {
                continue;
            };
            match visibility(target.role, &class) {
                Visibility::Hidden => {}
                Visibility::Masked => parts.push(mask(&root)),
                Visibility::Full => parts.push(root),
            }
        }
        let collection = self
            .collections
            .find(target.owner, Kind::Calendar, &target.uri)
            .await?;
        Ok(feed::merge(&collection.display_name, &parts))
    }

    async fn write_entries(
        &self,
        owner: i64,
        uri: &str,
        entries: &[Entry],
        replace_all: bool,
    ) -> Result<Imported> {
        let existing: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT o.uri, o.uid, o.data FROM dav_objects o JOIN dav_collections c ON c.id = o.collection_id \
             WHERE c.owner_id = $1 AND c.kind = 'calendar' AND c.uri = $2",
        )
        .bind(owner)
        .bind(uri)
        .fetch_all(self.collections.pool())
        .await?;
        let known: HashMap<&str, (&str, &str)> = existing
            .iter()
            .map(|(name, uid, data)| (uid.as_str(), (name.as_str(), data.as_str())))
            .collect();
        let mut report = Imported::default();
        let mut ops = Vec::new();
        for entry in entries {
            match known.get(entry.uid.as_str()) {
                Some((_, data)) if *data == entry.data => {}
                Some((name, _)) => {
                    report.updated += 1;
                    ops.push(put(uri, name, &entry.data));
                }
                None => {
                    report.added += 1;
                    ops.push(put(uri, &feed::object_name(&entry.uid), &entry.data));
                }
            }
        }
        if replace_all {
            for (name, uid, _) in &existing {
                if !entries.iter().any(|entry| &entry.uid == uid) {
                    report.removed += 1;
                    ops.push(Op {
                        calendar: uri.to_owned(),
                        uri: name.clone(),
                        action: Action::Remove { if_match: None },
                    });
                }
            }
        }
        for chunk in ops.chunks(CHUNK) {
            self.collections
                .deliver(owner, Kind::Calendar, chunk)
                .await?;
        }
        Ok(report)
    }
}

fn put(calendar: &str, name: &str, data: &str) -> Op {
    Op {
        calendar: calendar.to_owned(),
        uri: name.to_owned(),
        action: Action::Put {
            data: data.to_owned(),
            condition: Condition::None,
        },
    }
}
