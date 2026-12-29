use std::collections::{BTreeSet, HashMap};

use sqlx::PgConnection;

use super::{AgentApp, Agents, WRITE};
use acloud_base::{Error, Result};

const MAX_APPS: usize = 64;

pub(super) fn validate(apps: &[AgentApp], scopes: i32) -> Result<()> {
    let named: BTreeSet<&str> = apps.iter().map(|app| app.plugin.as_str()).collect();
    if apps.len() > MAX_APPS || named.len() != apps.len() {
        return Err(Error::invalid("apps", "choose each app once, 64 at most"));
    }
    if scopes & WRITE == 0 && apps.iter().any(|app| app.may_write) {
        return Err(Error::invalid(
            "apps",
            "an app may only change when the token may write",
        ));
    }
    Ok(())
}

pub(super) async fn choose(db: &mut PgConnection, token: i64, apps: &[AgentApp]) -> Result<()> {
    for app in apps {
        let added = sqlx::query(
            "INSERT INTO agent_token_apps (token_id, plugin_id, may_write) \
             SELECT $1, id, $3 FROM plugins WHERE id = $2",
        )
        .bind(token)
        .bind(&app.plugin)
        .bind(app.may_write)
        .execute(&mut *db)
        .await?;
        if added.rows_affected() == 0 {
            return Err(Error::invalid("apps", "this app is not installed"));
        }
    }
    Ok(())
}

impl Agents {
    pub async fn chosen_apps(&self, token: i64) -> Result<Vec<AgentApp>> {
        Ok(sqlx::query_as::<_, (String, bool)>(
            "SELECT plugin_id, may_write FROM agent_token_apps WHERE token_id = $1 \
             ORDER BY plugin_id",
        )
        .bind(token)
        .fetch_all(&self.db)
        .await?
        .into_iter()
        .map(|(plugin, may_write)| AgentApp { plugin, may_write })
        .collect())
    }

    pub async fn has_app(&self, user_id: i64, plugin: &str) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM agent_token_apps a \
             JOIN agent_tokens t ON t.id = a.token_id WHERE t.user_id = $1 AND a.plugin_id = $2)",
        )
        .bind(user_id)
        .bind(plugin)
        .fetch_one(&self.db)
        .await?)
    }

    pub(super) async fn apps_of(&self, user_id: i64) -> Result<HashMap<i64, Vec<AgentApp>>> {
        let rows: Vec<(i64, String, bool)> = sqlx::query_as(
            "SELECT a.token_id, a.plugin_id, a.may_write FROM agent_token_apps a \
             JOIN agent_tokens t ON t.id = a.token_id WHERE t.user_id = $1 ORDER BY a.plugin_id",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await?;
        let mut by_token: HashMap<i64, Vec<AgentApp>> = HashMap::new();
        for (token, plugin, may_write) in rows {
            by_token
                .entry(token)
                .or_default()
                .push(AgentApp { plugin, may_write });
        }
        Ok(by_token)
    }
}

pub async fn leave_app(db: &mut PgConnection, person: i64, plugin: &str) -> Result<u64> {
    let removed = sqlx::query(
        "DELETE FROM agent_token_apps a USING agent_tokens t \
         WHERE t.id = a.token_id AND t.user_id = $1 AND a.plugin_id = $2",
    )
    .bind(person)
    .bind(plugin)
    .execute(db)
    .await?;
    Ok(removed.rows_affected())
}
