use std::collections::BTreeMap;

use sqlx::PgConnection;
use sqlx::types::Json;

use crate::secret::unix_now;
use crate::{Error, Result, Tx, is_own_path};

const MAX_TITLE: usize = 300;
const MAX_LIST: i64 = 100;
const FORGET_PERSON: &str = "DELETE FROM suite_notifications WHERE id = ANY(ARRAY(
    SELECT id FROM suite_notifications WHERE user_id = $1 LIMIT $2))";
pub const FORGET: [&str; 2] = [
    "DELETE FROM suite_notifications WHERE app = $1 AND plugin_tenant IS NOT NULL",
    "DELETE FROM notification_preferences WHERE app = $1",
];

#[derive(Clone, Debug)]
pub struct Notice<'a> {
    pub app: &'a str,
    pub kind: &'a str,
    pub title: &'a str,
    pub details: BTreeMap<String, String>,
    pub href: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Received {
    pub id: i64,
    pub app: String,
    pub kind: String,
    pub title: String,
    pub details: Json<BTreeMap<String, String>>,
    pub href: Option<String>,
    pub created_at: i64,
    pub read_at: Option<i64>,
}

#[derive(Clone, Copy, Debug)]
pub enum Which<'a> {
    All,
    One(i64),
    App(&'a str),
}

pub async fn notify(tx: &mut Tx, people: &[i64], notice: &Notice<'_>) -> Result<()> {
    leave(tx.conn().await?, people, notice).await
}

pub async fn leave(c: &mut PgConnection, people: &[i64], notice: &Notice<'_>) -> Result<()> {
    if notice.href.is_some_and(|href| !is_own_path(href)) {
        return Err(Error::invalid("href", "must be a path of this server"));
    }
    if people.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO suite_notifications (user_id, app, kind, title, details, href, created_at)
         SELECT person, $2, $3, $4, $5, $6, $7 FROM unnest($1::bigint[]) AS person
         WHERE NOT EXISTS (SELECT FROM notification_preferences
             WHERE user_id = person AND app = $2 AND NOT enabled)",
    )
    .bind(people)
    .bind(notice.app)
    .bind(notice.kind)
    .bind(notice.title.chars().take(MAX_TITLE).collect::<String>())
    .bind(Json(&notice.details))
    .bind(notice.href)
    .bind(unix_now())
    .execute(c)
    .await?;
    Ok(())
}

pub async fn received(
    c: &mut PgConnection,
    person: i64,
    limit: i64,
    language: Option<&str>,
) -> Result<Vec<Received>> {
    Ok(sqlx::query_as(
        "SELECT id, app, kind, COALESCE(titles ->> COALESCE($3,
             (SELECT language FROM users WHERE users.id = $1)), title) AS title,
             details, href, created_at, read_at
         FROM suite_notifications WHERE user_id = $1 ORDER BY id DESC LIMIT $2",
    )
    .bind(person)
    .bind(limit.clamp(1, MAX_LIST))
    .bind(language)
    .fetch_all(c)
    .await?)
}

pub async fn unread(c: &mut PgConnection, person: i64) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM suite_notifications WHERE user_id = $1 AND read_at IS NULL",
    )
    .bind(person)
    .fetch_one(c)
    .await?)
}

pub async fn mark_read(tx: &mut Tx, person: i64, which: Which<'_>) -> Result<()> {
    let (id, app) = match which {
        Which::All => (None, None),
        Which::One(id) => (Some(id), None),
        Which::App(app) => (None, Some(app)),
    };
    sqlx::query(
        "UPDATE suite_notifications SET read_at = $4 WHERE user_id = $1 AND read_at IS NULL
         AND ($2::bigint IS NULL OR id = $2) AND ($3::text IS NULL OR app = $3)",
    )
    .bind(person)
    .bind(id)
    .bind(app)
    .bind(unix_now())
    .execute(tx.conn().await?)
    .await?;
    Ok(())
}

pub async fn muted(c: &mut PgConnection, person: i64) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT app FROM notification_preferences WHERE user_id = $1 AND NOT enabled",
    )
    .bind(person)
    .fetch_all(c)
    .await?)
}

pub async fn mute(tx: &mut Tx, person: i64, app: &str, is_muted: bool) -> Result<()> {
    sqlx::query(
        "INSERT INTO notification_preferences (user_id, app, enabled) VALUES ($1, $2, $3)
         ON CONFLICT (user_id, app) DO UPDATE SET enabled = excluded.enabled",
    )
    .bind(person)
    .bind(app)
    .bind(!is_muted)
    .execute(tx.conn().await?)
    .await?;
    Ok(())
}

pub async fn forget_person(c: &mut PgConnection, person: i64, most: i64) -> Result<bool> {
    let forgotten = sqlx::query(FORGET_PERSON)
        .bind(person)
        .bind(most)
        .execute(c)
        .await?;
    Ok(forgotten.rows_affected() == 0)
}

pub async fn forget_app(c: &mut PgConnection, app: &str) -> Result<()> {
    for statement in FORGET {
        sqlx::query(statement).bind(app).execute(&mut *c).await?;
    }
    Ok(())
}
