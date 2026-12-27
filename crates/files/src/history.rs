use std::collections::BTreeMap;

use acloud_base::notices::{Notice, notify};
use acloud_base::secret::unix_now;
use acloud_base::{Ctx, Error, Result, Tx};
use sqlx::PgConnection;

use crate::seen::{readable, readers};

const ACTIVITY: &str = include_str!("../sql/history/activity.sql");
const COMMENTS: &str = include_str!("../sql/history/comments.sql");
const COMMENT: &str = include_str!("../sql/history/comment.sql");
const DELETE_COMMENT: &str = include_str!("../sql/history/delete_comment.sql");
const AUDIENCE: &str = include_str!("../sql/history/audience.sql");
const RECORD: &str = "INSERT INTO file_activity (node_id, actor_id, kind, detail, created_at)
    VALUES ($1, $2, $3, $4, $5)";
const PROLONG: &str = "UPDATE file_activity SET created_at = $3
    WHERE id = (SELECT max(id) FROM file_activity WHERE node_id = $1)
      AND actor_id = $2 AND kind = 'updated'";
const MAX_ACTIVITY: i64 = 100;
const MAX_COMMENTS: i64 = 500;
const MAX_BODY: usize = 4000;
const EXCERPT: usize = 120;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Activity {
    pub id: i64,
    pub actor_id: Option<i64>,
    pub actor: Option<String>,
    pub kind: String,
    pub detail: Option<String>,
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Comment {
    pub id: i64,
    pub author_id: Option<i64>,
    pub author: Option<String>,
    pub body: String,
    pub created_at: i64,
    pub can_delete: bool,
}

pub async fn activity(c: &mut PgConnection, ctx: &Ctx<'_>, node: i64) -> Result<Vec<Activity>> {
    readable(c, ctx, node).await?;
    Ok(sqlx::query_as(ACTIVITY)
        .bind(node)
        .bind(MAX_ACTIVITY)
        .fetch_all(c)
        .await?)
}

pub async fn record(
    c: &mut PgConnection,
    node: i64,
    person: i64,
    kind: &str,
    detail: Option<&str>,
) -> Result<()> {
    sqlx::query(RECORD)
        .bind(node)
        .bind(person)
        .bind(kind)
        .bind(detail)
        .bind(unix_now())
        .execute(c)
        .await?;
    Ok(())
}

pub async fn record_running(c: &mut PgConnection, node: i64, person: i64) -> Result<()> {
    let prolonged = sqlx::query(PROLONG)
        .bind(node)
        .bind(person)
        .bind(unix_now())
        .execute(&mut *c)
        .await?;
    if prolonged.rows_affected() == 0 {
        record(c, node, person, "updated", None).await?;
    }
    Ok(())
}

pub async fn comments(c: &mut PgConnection, ctx: &Ctx<'_>, node: i64) -> Result<Vec<Comment>> {
    let person = ctx.require_person()?;
    let file = readable(c, ctx, node).await?;
    Ok(sqlx::query_as(COMMENTS)
        .bind(node)
        .bind(file.owner_id == person)
        .bind(person)
        .bind(MAX_COMMENTS)
        .fetch_all(c)
        .await?)
}

pub async fn comment(tx: &mut Tx, ctx: &Ctx<'_>, node: i64, body: &str) -> Result<Comment> {
    let person = ctx.require_person()?;
    let c = tx.conn().await?;
    let file = readable(c, ctx, node).await?;
    let body = body.trim();
    if body.is_empty() || body.chars().count() > MAX_BODY {
        return Err(Error::invalid("body", "use 1 to 4000 characters"));
    }
    let comment: Comment = sqlx::query_as(COMMENT)
        .bind(node)
        .bind(person)
        .bind(body)
        .bind(unix_now())
        .fetch_one(&mut *c)
        .await?;
    record(c, node, person, "commented", None).await?;
    let near: Vec<(i64, i32)> = sqlx::query_as(AUDIENCE)
        .bind(node)
        .bind(person)
        .bind(unix_now())
        .fetch_all(&mut *c)
        .await?;
    let audience = readers(c, ctx, &near).await?;
    let author = comment.author.clone().unwrap_or_default();
    let notice = Notice {
        app: "files",
        kind: "comment",
        title: &file.name,
        details: BTreeMap::from([
            ("name".to_owned(), file.name.clone()),
            ("author".to_owned(), author),
            ("excerpt".to_owned(), body.chars().take(EXCERPT).collect()),
        ]),
        href: Some(&format!(
            "/files/folders/{node}?select={node}&panel=comments"
        )),
    };
    notify(tx, &audience, &notice).await?;
    Ok(comment)
}

pub async fn delete_comment(tx: &mut Tx, ctx: &Ctx<'_>, node: i64, id: i64) -> Result<()> {
    let person = ctx.require_person()?;
    let c = tx.conn().await?;
    let file = readable(c, ctx, node).await?;
    let is_deleted: bool = sqlx::query_scalar(DELETE_COMMENT)
        .bind(id)
        .bind(node)
        .bind(file.owner_id == person)
        .bind(person)
        .fetch_one(c)
        .await?;
    if is_deleted {
        Ok(())
    } else {
        Err(Error::Forbidden)
    }
}
