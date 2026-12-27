use acloud_base::{Ask, only};
use acloud_core::Cloud;
use acloud_core::agents::AgentSession;
use acloud_files::{Entry, Of, Search, View, Which, Within, find, list};
use acloud_rights::zones::TrustContext;
use serde_json::{Value, json};

use crate::outcome::Refused;

pub struct Caller<'a> {
    pub cloud: &'a Cloud,
    pub session: &'a AgentSession,
    pub trust: Option<&'a TrustContext>,
}

impl Caller<'_> {
    fn user(&self) -> i64 {
        self.session.user_id
    }

    pub(crate) async fn allow(&self, node_id: i64) -> Result<(), Refused> {
        if self.cloud.agents.allows(self.session, node_id).await? {
            Ok(())
        } else {
            Err(Refused::outside())
        }
    }

    pub(crate) async fn allow_below(&self, node_id: i64) -> Result<(), Refused> {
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

    pub(crate) async fn entry(&self, node_id: i64) -> Result<Entry, Refused> {
        self.allow(node_id).await?;
        let mut c = self.cloud.base.connection().await?;
        let found = find(&mut c, &self.acting(), Which::Ids(&[node_id])).await?;
        Ok(only(found)?)
    }

    pub(crate) fn acting(&self) -> acloud_base::Ctx<'_> {
        acloud_base::Ctx::agent(self.user(), Some(self.session.token_id), &self.cloud.iam)
    }

    pub(crate) async fn listed(&self, of: Of<'_>, most: u16) -> Result<Vec<Entry>, Refused> {
        let mut c = self.cloud.base.connection().await?;
        let ask = Ask::first(most);
        let page = list(&mut c, &self.acting(), of, &View::default(), &ask).await?;
        Ok(page.items)
    }

    pub(crate) async fn found(
        &self,
        (text, types): (&str, &[String]),
        most: u16,
    ) -> Result<Vec<Entry>, Refused> {
        if text.trim().is_empty() {
            return Ok(Vec::new());
        }
        let granted = self.cloud.agents.roots(self.session).await?;
        let search = Search {
            text,
            within: Within::Below(&granted),
            is_dir: (!types.is_empty()).then_some(false),
            types,
        };
        self.listed(Of::Matching(&search), most).await
    }
}

pub(crate) fn describe(entry: &Entry) -> Value {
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
    use acloud_core::agents::{NewAgentToken, READ, WRITE};
    use acloud_core::users::NewUser;
    use sqlx::PgPool;

    use super::Caller;

    async fn key_of_an_administrator(cloud: &Cloud) -> String {
        let new = NewUser {
            username: "ann".to_owned(),
            display_name: "Ann".to_owned(),
            email: None,
            password: "correct horse battery".to_owned(),
            is_admin: true,
            quota_bytes: None,
        };
        let ann = cloud
            .users
            .create(&acloud_core::iam::By::System("test"), new)
            .await
            .expect("a person")
            .id;
        let files = cloud.files();
        let home = files.root(ann).await.expect("a home").node.id;
        let folder = files.create_dir(ann, home, "docs").await.expect("a folder");
        let token = NewAgentToken {
            apps: Vec::new(),
            name: "agent".to_owned(),
            scopes: READ | WRITE,
            folder_ids: vec![folder.node.id],
            days: 30,
        };
        cloud.agents.issue(ann, token).await.expect("a token").1
    }

    #[sqlx::test(migrations = "../core/migrations")]
    async fn the_agent_of_an_administrator_does_not_administer(pool: PgPool) {
        let data = tempfile::tempdir().expect("a folder");
        let cloud = Cloud::with_pool(pool, data.path()).expect("the cloud");
        let key = key_of_an_administrator(&cloud).await;
        let session = cloud.agents.authenticate(&key).await.expect("a session");
        let caller = Caller {
            cloud: &cloud,
            session: &session,
            trust: None,
        };

        let mut c = cloud.base.connection().await.expect("a connection");
        let shared = caller.acting().require(&mut c, "files.share.link").await;
        let administered = caller.acting().require(&mut c, ADMINISTER).await;

        assert!(shared.is_ok());
        assert!(matches!(administered, Err(Error::Forbidden)));
    }
}
