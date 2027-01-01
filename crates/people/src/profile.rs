use jiff::Timestamp;
use jiff::tz::TimeZoneDatabase;
use sqlx::{PgConnection, PgPool};

use crate::line::one_line;
use acloud_base::secret::unix_now;
use acloud_base::{Attempts, Db, Error, Result};

fn is_time_zone(name: &str) -> bool {
    TimeZoneDatabase::bundled()
        .get(name)
        .is_ok_and(|zone| zone.iana_name() == Some(name))
}

fn known_time_zone(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.len() > 64 || !is_time_zone(name) {
        return Err(Error::invalid("timeZone", "unknown time zone"));
    }
    Ok(name)
}

const DAY_SECONDS: i64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    pub start: i64,
    pub end: i64,
}

impl Day {
    #[must_use]
    pub fn of(now: i64, zone: &str) -> Self {
        let there = || {
            let zone = TimeZoneDatabase::bundled().get(zone)?;
            let here = Timestamp::from_second(now)?.to_zoned_datetime(zone);
            let start = here.start_of_day()?;
            let end = here.tomorrow()?.start_of_day()?;
            Ok::<_, jiff::Error>(Self {
                start: start.timestamp().as_second(),
                end: end.timestamp().as_second(),
            })
        };
        there().unwrap_or_else(|_| {
            let start = now - now.rem_euclid(DAY_SECONDS);
            Self {
                start,
                end: start + DAY_SECONDS,
            }
        })
    }
}

pub const MAX_AVATAR_BYTES: usize = 512 * 1024;

#[derive(Clone)]
pub struct Profiles {
    db: PgPool,
}

const EXPORTS_PER_HOUR: Attempts = Attempts::new(3, 3600);

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct ExportedFile {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub is_dir: bool,
    pub size: i64,
    pub mtime: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Avatar {
    pub png: Vec<u8>,
    pub version: i64,
}

pub async fn avatar_version(c: &mut PgConnection, user: i64) -> Result<Option<i64>> {
    Ok(
        sqlx::query_scalar("SELECT updated_at FROM user_avatars WHERE user_id = $1")
            .bind(user)
            .fetch_optional(c)
            .await?,
    )
}

impl Profiles {
    pub const fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn allow_export(&self, user: i64) -> Result<()> {
        let db = Db::new(self.db.clone());
        EXPORTS_PER_HOUR.count(&db, &format!("export:{user}")).await
    }

    pub async fn exported_ids(&self, user: i64) -> Result<Vec<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT n.id FROM nodes n
             WHERE n.owner_id = $1 AND n.parent_id IS NOT NULL AND n.trashed_at IS NULL
               AND n.parent_id NOT IN (SELECT w.id FROM waiting_folders($1) w)
             ORDER BY n.id",
        )
        .bind(user)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn exported_files(&self, user: i64, ids: &[i64]) -> Result<Vec<ExportedFile>> {
        Ok(sqlx::query_as(
            "SELECT n.id, n.parent_id, n.name, n.is_dir, n.size, n.mtime FROM nodes n
             WHERE n.id = ANY($2) AND n.owner_id = $1 AND n.trashed_at IS NULL
               AND NOT ((SELECT receives_files($1)) AND waits_for($1, n.id))
             ORDER BY n.id",
        )
        .bind(user)
        .bind(ids)
        .fetch_all(&self.db)
        .await?)
    }

    async fn time_zone(&self, user: i64) -> Result<String> {
        Ok(
            sqlx::query_scalar("SELECT time_zone FROM users WHERE id = $1")
                .bind(user)
                .fetch_optional(&self.db)
                .await?
                .unwrap_or_default(),
        )
    }

    pub async fn today(&self, user: i64, zone: &str) -> Result<Day> {
        let kept = self.time_zone(user).await?;
        let zone = if kept.is_empty() { zone } else { &kept };
        Ok(Day::of(unix_now(), zone))
    }

    pub async fn set_time_zone(&self, user: i64, zone: &str) -> Result<()> {
        let zone = match zone.trim() {
            "" => "",
            named => known_time_zone(named)?,
        };
        let changed = sqlx::query("UPDATE users SET time_zone = $2 WHERE id = $1 AND NOT is_team")
            .bind(user)
            .bind(zone)
            .execute(&self.db)
            .await?;
        if changed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub async fn keep_first_time_zone(&self, user: i64, zone: &str) -> Result<()> {
        sqlx::query(
            "UPDATE users SET time_zone = $2 WHERE id = $1 AND time_zone = '' AND NOT is_team",
        )
        .bind(user)
        .bind(known_time_zone(zone)?)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn language(&self, user: i64) -> Result<String> {
        Ok(
            sqlx::query_scalar("SELECT language FROM users WHERE id = $1")
                .bind(user)
                .fetch_optional(&self.db)
                .await?
                .unwrap_or_default(),
        )
    }

    pub async fn remember_language(&self, user: i64, language: &str) -> Result<()> {
        sqlx::query("UPDATE users SET language = $2 WHERE id = $1 AND language <> $2")
            .bind(user)
            .bind(language)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn set_identity(
        &self,
        user: i64,
        display_name: &str,
        email: Option<&str>,
    ) -> Result<()> {
        let name = one_line(display_name);
        if name.is_empty() || name.chars().count() > 128 {
            return Err(Error::invalid("displayName", "use 1 to 128 characters"));
        }
        let email = email.map(str::trim).filter(|text| !text.is_empty());
        if email.is_some_and(|text| text.len() > 254 || !text.contains('@')) {
            return Err(Error::invalid("email", "this is not an email address"));
        }
        let changed = sqlx::query(
            "UPDATE users SET display_name = $2, email = $3, \
             email_confirmed = email_confirmed AND lower(email) IS NOT DISTINCT FROM lower($3) WHERE id = $1 AND NOT is_team",
        )
        .bind(user)
        .bind(name)
        .bind(email)
        .execute(&self.db)
        .await
        .map_err(|error| Error::from(error).or_exists("email"))?;
        if changed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub async fn avatar(&self, user: i64) -> Result<Option<Avatar>> {
        let found: Option<(Vec<u8>, i64)> =
            sqlx::query_as("SELECT png, updated_at FROM user_avatars WHERE user_id = $1")
                .bind(user)
                .fetch_optional(&self.db)
                .await?;
        Ok(found.map(|(png, version)| Avatar { png, version }))
    }

    pub async fn set_avatar(&self, user: i64, png: &[u8]) -> Result<i64> {
        if png.is_empty() || png.len() > MAX_AVATAR_BYTES {
            return Err(Error::invalid("avatar", "the picture is too large"));
        }
        let version = unix_now();
        sqlx::query(
            "INSERT INTO user_avatars (user_id, png, updated_at) VALUES ($1, $2, $3)
             ON CONFLICT (user_id) DO UPDATE SET png = excluded.png, updated_at = excluded.updated_at",
        )
        .bind(user)
        .bind(png)
        .bind(version)
        .execute(&self.db)
        .await?;
        Ok(version)
    }

    pub async fn remove_avatar(&self, user: i64) -> Result<()> {
        sqlx::query("DELETE FROM user_avatars WHERE user_id = $1")
            .bind(user)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}

pub async fn start_page(db: &PgPool, user: i64) -> Result<String> {
    Ok(
        sqlx::query_scalar("SELECT start_page FROM users WHERE id = $1")
            .bind(user)
            .fetch_one(db)
            .await?,
    )
}

pub async fn set_start_page(db: &PgPool, user: i64, page: &str) -> Result<()> {
    if !["home", "files"].contains(&page) {
        return Err(Error::invalid("page", "unknown start page"));
    }
    sqlx::query("UPDATE users SET start_page = $2 WHERE id = $1")
        .bind(user)
        .bind(page)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Day;

    const HOUR: i64 = 3600;

    #[test]
    fn a_day_begins_and_ends_at_midnight_of_the_place() {
        let noon = 1_781_697_600;
        let utc = Day::of(noon, "Etc/UTC");
        assert_eq!((utc.start, utc.end), (noon - 12 * HOUR, noon + 12 * HOUR));
        assert_eq!(Day::of(noon, "Nowhere/Land"), utc);
        assert_eq!(Day::of(noon, ""), utc);
        let berlin = Day::of(noon, "Europe/Berlin");
        assert_eq!(berlin.start, utc.start - 2 * HOUR);
        assert_eq!(Day::of(noon, "Pacific/Auckland").start, noon);
    }

    #[test]
    fn a_day_of_a_clock_change_is_shorter_or_longer() {
        let hours = |now| {
            let day = Day::of(now, "Europe/Berlin");
            (day.end - day.start) / HOUR
        };
        assert_eq!(hours(1_774_785_600), 23);
        assert_eq!(hours(1_792_929_600), 25);
    }
}
