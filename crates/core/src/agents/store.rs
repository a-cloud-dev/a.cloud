use std::collections::HashMap;

use acloud_base::Ctx;
use acloud_files::{Entry, Which, find};

use super::{
    AgentApp, AgentFolder, AgentToken, Agents, MAX_DAYS, READ, SECRET_PREFIX, WRITE, apps,
};
use crate::secret::{digest, random_token, unix_now};
use crate::{Error, Result};

const MAX_FOLDERS: usize = 20;
const SECONDS_PER_DAY: i64 = 86_400;

#[derive(sqlx::FromRow)]
struct TokenRow {
    id: i64,
    user_id: i64,
    name: String,
    scopes: i32,
    created_at: i64,
    expires_at: i64,
    last_used_at: Option<i64>,
    revoked_at: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct FolderRow {
    token_id: i64,
    id: i64,
    name: String,
}

#[derive(Clone, Debug)]
pub struct NewAgentToken {
    pub name: String,
    pub scopes: i32,
    pub folder_ids: Vec<i64>,
    pub apps: Vec<AgentApp>,
    pub days: i64,
}

fn validate(new: &NewAgentToken) -> Result<String> {
    let name = new.name.trim();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(Error::invalid("name", "use 1 to 64 characters"));
    }
    if new.scopes & READ == 0 || new.scopes & !(READ | WRITE) != 0 {
        return Err(Error::invalid(
            "scopes",
            "reading is always included; add write",
        ));
    }
    if new.folder_ids.is_empty() || new.folder_ids.len() > MAX_FOLDERS {
        return Err(Error::invalid("folders", "choose between 1 and 20 folders"));
    }
    apps::validate(&new.apps, new.scopes)?;
    if !(1..=MAX_DAYS).contains(&new.days) {
        return Err(Error::invalid("days", "an agent token lasts 1 to 365 days"));
    }
    Ok(name.to_owned())
}

impl Agents {
    async fn require_folders(&self, user_id: i64, ids: &[i64]) -> Result<()> {
        let mut c = self.base.connection().await?;
        let ctx = Ctx::person(user_id, &self.iam);
        let found = find(&mut c, &ctx, Which::Ids(ids)).await?;
        if ids
            .iter()
            .any(|id| found.iter().all(|one| one.node.id != *id))
        {
            return Err(Error::NotFound);
        }
        let is_open = |one: &Entry| one.node.is_dir && one.node.trashed_at.is_none();
        if found.iter().all(is_open) {
            Ok(())
        } else {
            Err(Error::invalid("folders", "only folders can be chosen"))
        }
    }

    pub async fn issue(&self, user_id: i64, new: NewAgentToken) -> Result<(AgentToken, String)> {
        let name = validate(&new)?;
        self.require_folders(user_id, &new.folder_ids).await?;
        let secret = format!("{SECRET_PREFIX}{}", random_token(40));
        let now = unix_now();
        let mut tx = self.db.begin().await?;
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO agent_tokens (user_id, name, token_hash, scopes, created_at, expires_at) \
             VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
        )
        .bind(user_id)
        .bind(&name)
        .bind(digest(&secret).to_vec())
        .bind(new.scopes)
        .bind(now)
        .bind(now + new.days * SECONDS_PER_DAY)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO agent_token_folders (token_id, node_id) SELECT $1, unnest($2::bigint[]) \
             ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(&new.folder_ids)
        .execute(&mut *tx)
        .await?;
        apps::choose(&mut tx, id, &new.apps).await?;
        tx.commit().await?;
        let token = self.find(user_id, id).await?;
        Ok((token, secret))
    }

    pub async fn find(&self, user_id: i64, id: i64) -> Result<AgentToken> {
        self.list(user_id)
            .await?
            .into_iter()
            .find(|token| token.id == id)
            .ok_or(Error::NotFound)
    }

    pub async fn list(&self, user_id: i64) -> Result<Vec<AgentToken>> {
        let rows: Vec<TokenRow> = sqlx::query_as(
            "SELECT id, user_id, name, scopes, created_at, expires_at, last_used_at, revoked_at \
             FROM agent_tokens WHERE user_id = $1 ORDER BY id DESC",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await?;
        let folders: Vec<FolderRow> = sqlx::query_as(
            "SELECT f.token_id, n.id, n.name FROM agent_token_folders f \
             JOIN agent_tokens t ON t.id = f.token_id JOIN nodes n ON n.id = f.node_id \
             WHERE t.user_id = $1 ORDER BY n.name",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await?;
        let mut by_token: HashMap<i64, Vec<AgentFolder>> = HashMap::new();
        for row in folders {
            by_token.entry(row.token_id).or_default().push(AgentFolder {
                id: row.id,
                name: row.name,
            });
        }
        let mut apps = self.apps_of(user_id).await?;
        Ok(rows
            .into_iter()
            .map(|row| AgentToken {
                apps: apps.remove(&row.id).unwrap_or_default(),
                folders: by_token.remove(&row.id).unwrap_or_default(),
                id: row.id,
                user_id: row.user_id,
                name: row.name,
                scopes: row.scopes,
                created_at: row.created_at,
                expires_at: row.expires_at,
                last_used_at: row.last_used_at,
                revoked_at: row.revoked_at,
            })
            .collect())
    }

    pub async fn revoke(&self, user_id: i64, id: i64) -> Result<()> {
        let changed = sqlx::query(
            "UPDATE agent_tokens SET revoked_at = $3 WHERE id = $2 AND user_id = $1 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .bind(id)
        .bind(unix_now())
        .execute(&self.db)
        .await?;
        if changed.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }
}
