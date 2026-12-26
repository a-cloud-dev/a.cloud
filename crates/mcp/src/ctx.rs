use acloud_base::{Ask, only};
use acloud_core::Cloud;
use acloud_core::agents::AgentSession;
use acloud_files::{Entry, Of, Search, View, Which, Within, find, list};
use serde_json::{Value, json};

use crate::outcome::Refused;

pub struct Ctx<'a> {
    pub cloud: &'a Cloud,
    pub session: &'a AgentSession,
}

impl Ctx<'_> {
    pub fn user(&self) -> i64 {
        self.session.user_id
    }

    pub async fn allow(&self, node_id: i64) -> Result<(), Refused> {
        if self.cloud.agents.allows(self.session, node_id).await? {
            Ok(())
        } else {
            Err(Refused::outside())
        }
    }

    pub async fn allow_below(&self, node_id: i64) -> Result<(), Refused> {
        if self
            .cloud
            .agents
            .allows_below(self.session, node_id)
            .await?
        {
            return Ok(());
        }
        if self.cloud.agents.allows(self.session, node_id).await? {
            Err(Refused::Invalid(
                "a folder granted to this agent itself cannot be moved or trashed, only what is inside it".to_owned(),
            ))
        } else {
            Err(Refused::outside())
        }
    }

    pub async fn entry(&self, node_id: i64) -> Result<Entry, Refused> {
        self.allow(node_id).await?;
        let mut c = self.cloud.base.connection().await?;
        let found = find(&mut c, &self.acting(), Which::Ids(&[node_id])).await?;
        Ok(only(found)?)
    }

    pub fn acting(&self) -> acloud_base::Ctx<'_> {
        acloud_base::Ctx::agent(self.user(), &self.cloud.iam)
    }

    pub async fn listed(&self, of: Of<'_>, most: u16) -> Result<Vec<Entry>, Refused> {
        let mut c = self.cloud.base.connection().await?;
        let ask = Ask::first(most);
        let page = list(&mut c, &self.acting(), of, &View::default(), &ask).await?;
        Ok(page.items)
    }

    pub async fn found(&self, text: &str, most: u16) -> Result<Vec<Entry>, Refused> {
        if text.trim().is_empty() {
            return Ok(Vec::new());
        }
        let search = Search {
            text,
            within: Within::Everything,
            is_dir: None,
            types: &[],
        };
        self.listed(Of::Matching(&search), most).await
    }
}

pub fn describe(entry: &Entry) -> Value {
    json!({
        "id": entry.node.id,
        "name": entry.name,
        "type": if entry.node.is_dir { "folder" } else { "file" },
        "size": entry.node.size,
        "mime": entry.node.mime,
        "modified": entry.node.mtime,
    })
}

#[cfg(test)]
mod tests {
    use acloud_base::{ADMINISTER, Error};
    use acloud_core::Cloud;
    use acloud_core::agents::AgentSession;
    use acloud_core::users::NewUser;
    use sqlx::PgPool;

    use super::Ctx;

    #[sqlx::test(migrations = "../core/migrations")]
    async fn the_agent_of_an_administrator_does_not_administer(pool: PgPool) {
        let data = tempfile::tempdir().expect("a folder");
        let cloud = Cloud::with_pool(pool, data.path()).expect("the cloud");
        let new = NewUser {
            username: "ann".to_owned(),
            display_name: "Ann".to_owned(),
            email: None,
            password: "correct horse battery".to_owned(),
            is_admin: true,
            quota_bytes: None,
        };
        let session = AgentSession {
            token_id: 1,
            user_id: cloud.users.create(new).await.expect("a person").id,
            name: "agent".to_owned(),
            scopes: i32::MAX,
        };
        let ctx = Ctx {
            cloud: &cloud,
            session: &session,
        };

        let mut c = cloud.base.connection().await.expect("a connection");
        let asked = ctx.acting().require(&mut c, ADMINISTER).await;

        assert!(matches!(asked, Err(Error::Forbidden)));
    }
}
