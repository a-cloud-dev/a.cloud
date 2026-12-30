use acloud_base::{Ask, only};
use acloud_core::Cloud;
use acloud_core::agents::AgentSession;
use acloud_files::{Entry, Of, Search, View, Which, Within, find, list};
use acloud_rights::zones::TrustContext;
use serde_json::{Value, json};

use crate::outcome::Refused;

#[derive(Clone, Copy)]
pub enum Who<'a> {
    Key(&'a AgentSession),
    Person(i64),
}

pub struct Caller<'a> {
    pub cloud: &'a Cloud,
    pub who: Who<'a>,
    pub trust: Option<&'a TrustContext>,
}

impl Caller<'_> {
    pub(crate) async fn may_use(&self, node_id: i64) -> Result<bool, Refused> {
        match self.who {
            Who::Key(session) => Ok(self.cloud.agents.allows(session, node_id).await?),
            Who::Person(_) => Ok(true),
        }
    }

    pub(crate) async fn allow(&self, node_id: i64) -> Result<(), Refused> {
        if self.may_use(node_id).await? {
            Ok(())
        } else {
            Err(Refused::outside())
        }
    }

    pub(crate) async fn allow_below(&self, node_id: i64) -> Result<(), Refused> {
        let Who::Key(session) = self.who else {
            return Ok(());
        };
        if self.cloud.agents.allows_below(session, node_id).await? {
            return Ok(());
        }
        if self.cloud.agents.allows(session, node_id).await? {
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

    pub(crate) async fn roots(&self) -> Result<Vec<i64>, Refused> {
        match self.who {
            Who::Key(session) => Ok(self.cloud.agents.roots(session).await?),
            Who::Person(_) => {
                let mut c = self.cloud.base.connection().await?;
                let home = find(&mut c, &self.acting(), Which::Path(&[])).await?;
                Ok(vec![only(home)?.node.id])
            }
        }
    }

    pub(crate) fn acting(&self) -> acloud_base::Ctx<'_> {
        let (user, key) = match self.who {
            Who::Key(session) => (session.user_id, Some(session.token_id)),
            Who::Person(user) => (user, None),
        };
        acloud_base::Ctx::agent(user, key, &self.cloud.iam)
    }

    pub(crate) async fn listed(&self, of: Of<'_>, most: u16) -> Result<Vec<Entry>, Refused> {
        let mut c = self.cloud.base.connection().await?;
        let ask = Ask::first(most);
        let page = list(&mut c, &self.acting(), of, &View::default(), &ask).await?;
        let Who::Key(session) = self.who else {
            return Ok(page.items);
        };
        let ids: Vec<i64> = page.items.iter().map(|entry| entry.node.id).collect();
        let allowed = self.cloud.agents.allowed_among(session, &ids).await?;
        let items = page.items.into_iter();
        Ok(items
            .filter(|entry| allowed.contains(&entry.node.id))
            .collect())
    }

    async fn within(
        &self,
        (text, types): (&str, &[String]),
        is_dir: Option<bool>,
        most: u16,
    ) -> Result<Vec<Entry>, Refused> {
        let granted = match self.who {
            Who::Key(_) => self.roots().await?,
            Who::Person(_) => Vec::new(),
        };
        let search = Search {
            text,
            within: match self.who {
                Who::Key(_) => Within::Below(&granted),
                Who::Person(_) => Within::Everything,
            },
            is_dir,
            types,
        };
        self.listed(Of::Matching(&search), most).await
    }

    pub(crate) async fn found(
        &self,
        (text, types): (&str, &[String]),
        most: u16,
    ) -> Result<Vec<Entry>, Refused> {
        if text.trim().is_empty() {
            return Ok(Vec::new());
        }
        let is_dir = (!types.is_empty()).then_some(false);
        self.within((text, types), is_dir, most).await
    }

    pub(crate) async fn changed(&self, most: u16) -> Result<Vec<Entry>, Refused> {
        self.within(("", &[]), Some(false), most).await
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

    use super::{Caller, Who};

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
    async fn whoever_acts_for_an_administrator_does_not_administer(pool: PgPool) {
        let data = tempfile::tempdir().expect("a folder");
        let cloud = Cloud::with_pool(pool, data.path()).expect("the cloud");
        let key = key_of_an_administrator(&cloud).await;
        let session = cloud.agents.authenticate(&key).await.expect("a session");
        let mut c = cloud.base.connection().await.expect("a connection");

        for (name, who) in [
            ("a key", Who::Key(&session)),
            ("the assistant", Who::Person(session.user_id)),
        ] {
            let caller = Caller {
                cloud: &cloud,
                who,
                trust: None,
            };
            let shared = caller.acting().require(&mut c, "files.share.link").await;
            let administered = caller.acting().require(&mut c, ADMINISTER).await;

            assert!(shared.is_ok(), "{name}");
            assert!(matches!(administered, Err(Error::Forbidden)), "{name}");
        }
    }
}
