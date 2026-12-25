use std::collections::BTreeMap;

use acloud_base::Db;
use acloud_base::notices::{Notice, notify};

use super::{Files, read};
use crate::secret::unix_now;
use crate::{Error, Result};

const MAX_BODY: usize = 4000;
const MAX_LISTED: i64 = 500;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Comment {
    pub id: i64,
    pub author_id: Option<i64>,
    pub author: Option<String>,
    pub body: String,
    pub created_at: i64,
}

const LIST: &str = "SELECT c.id, c.author_id, u.display_name AS author, c.body, c.created_at
    FROM file_comments c LEFT JOIN users u ON u.id = c.author_id
    WHERE c.node_id = $1 ORDER BY c.id LIMIT $2";

const AUDIENCE: &str = "WITH RECURSIVE up AS (
        SELECT id, parent_id, owner_id FROM nodes WHERE id = $1
        UNION ALL
        SELECT n.id, n.parent_id, n.owner_id FROM nodes n JOIN up ON n.id = up.parent_id
    )
    SELECT DISTINCT person FROM (
        SELECT owner_id AS person FROM up WHERE id = $1
        UNION SELECT s.user_id FROM shares s JOIN up ON s.node_id = up.id WHERE s.user_id IS NOT NULL
        UNION SELECT m.user_id FROM shares s JOIN up ON s.node_id = up.id
            JOIN group_members m ON m.group_id = s.group_id
    ) audience WHERE person <> $2";

impl Files {
    pub async fn comments(&self, user_id: i64, node_id: i64) -> Result<Vec<Comment>> {
        let mut conn = self.db.acquire().await?;
        read::find(&mut conn, user_id, node_id).await?;

        Ok(sqlx::query_as(LIST)
            .bind(node_id)
            .bind(MAX_LISTED)
            .fetch_all(&mut *conn)
            .await?)
    }

    pub async fn add_comment(&self, user_id: i64, node_id: i64, body: &str) -> Result<Comment> {
        let entry = read::find(&mut *self.db.acquire().await?, user_id, node_id).await?;
        let body = body.trim();
        if body.is_empty() || body.chars().count() > MAX_BODY {
            return Err(Error::invalid("body", "use 1 to 4000 characters"));
        }
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO file_comments (node_id, author_id, body, created_at)
             VALUES ($1, $2, $3, $4) RETURNING id",
        )
        .bind(node_id)
        .bind(user_id)
        .bind(body)
        .bind(unix_now())
        .fetch_one(&self.db)
        .await?;
        self.record(node_id, user_id, "commented", None).await?;
        self.notify_comment(user_id, node_id, &entry.name, body)
            .await?;

        self.comments(user_id, node_id)
            .await?
            .into_iter()
            .find(|comment| comment.id == id)
            .ok_or(Error::NotFound)
    }

    pub async fn delete_comment(&self, user_id: i64, node_id: i64, comment_id: i64) -> Result<()> {
        let entry = read::find(&mut *self.db.acquire().await?, user_id, node_id).await?;
        let author: Option<Option<i64>> = sqlx::query_scalar(
            "SELECT author_id FROM file_comments WHERE id = $1 AND node_id = $2",
        )
        .bind(comment_id)
        .bind(node_id)
        .fetch_optional(&self.db)
        .await?;
        let author = author.ok_or(Error::NotFound)?;
        if author != Some(user_id) && entry.node.owner_id != user_id {
            return Err(Error::Forbidden);
        }
        sqlx::query("DELETE FROM file_comments WHERE id = $1")
            .bind(comment_id)
            .execute(&self.db)
            .await?;

        Ok(())
    }

    async fn notify_comment(
        &self,
        author: i64,
        node_id: i64,
        name: &str,
        body: &str,
    ) -> Result<()> {
        let who: String = sqlx::query_scalar("SELECT display_name FROM users WHERE id = $1")
            .bind(author)
            .fetch_one(&self.db)
            .await?;
        let audience: Vec<i64> = sqlx::query_scalar(AUDIENCE)
            .bind(node_id)
            .bind(author)
            .fetch_all(&self.db)
            .await?;
        let mut readers = Vec::with_capacity(audience.len());
        for person in audience {
            let mut conn = self.db.acquire().await?;
            if read::find(&mut conn, person, node_id).await.is_ok() {
                readers.push(person);
            }
        }
        let href = format!("/files/folders/{node_id}?select={node_id}&panel=comments");
        let notice = Notice {
            app: "files",
            kind: "comment",
            title: name,
            details: BTreeMap::from([
                ("name".to_owned(), name.to_owned()),
                ("author".to_owned(), who),
                ("excerpt".to_owned(), body.chars().take(120).collect()),
            ]),
            href: Some(&href),
        };
        let mut tx = Db::new(self.db.clone()).begin();
        notify(&mut tx, &readers, &notice).await?;
        tx.commit().await
    }
}
