use super::Iam;
use super::catalogue::{self, ActionDef};
use super::evaluate::Decision;
use super::held::Held;
use super::model::{Kind, Resource};
use crate::{Error, Result};

const MAX_PEOPLE: i64 = 1000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Explanation {
    pub user: Person,
    pub resource: Resource,
    pub label: String,
    pub action: String,
    pub decision: Decision,
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Person {
    pub id: i64,
    pub username: String,
    pub display_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WhoCan {
    pub person: Person,
    pub decision: Decision,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holding {
    pub resource: Resource,
    pub label: String,
    pub role: String,
    pub allowed: Vec<String>,
    pub denied: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WhatCan {
    pub user: Person,
    pub holdings: Vec<Holding>,
}

impl Iam {
    pub async fn explain(
        &self,
        actor: i64,
        user: i64,
        action: &str,
        resource: Resource,
    ) -> Result<Explanation> {
        self.require(actor, catalogue::MANAGE, Resource::SYSTEM)
            .await?;
        let person = self.person(user).await?;
        let decision = self.decide(user, action, resource).await?;
        Ok(Explanation {
            user: person,
            resource,
            label: self.label(resource).await?,
            action: action.to_owned(),
            decision,
        })
    }

    pub async fn who_can(
        &self,
        actor: i64,
        action: &str,
        resource: Resource,
    ) -> Result<Vec<WhoCan>> {
        self.require(actor, catalogue::MANAGE, Resource::SYSTEM)
            .await?;
        let people: Vec<Person> = sqlx::query_as(
            "SELECT id, username, display_name FROM users ORDER BY lower(display_name), id LIMIT $1",
        )
        .bind(MAX_PEOPLE)
        .fetch_all(&self.db)
        .await?;
        let mut found = Vec::new();
        for person in people {
            let decision = self.decide(person.id, action, resource).await?;
            if decision.allowed {
                found.push(WhoCan { person, decision });
            }
        }
        Ok(found)
    }

    pub async fn what_can(&self, actor: i64, user: i64) -> Result<WhatCan> {
        self.require(actor, catalogue::MANAGE, Resource::SYSTEM)
            .await?;
        let person = self.person(user).await?;
        let mut holdings = Vec::new();
        for resource in self.resources_of(user).await? {
            let holding = if resource.kind == Kind::Plugin {
                self.plugin_holding(user, resource).await?
            } else {
                let held = self.held(user, resource).await?;
                self.holding(user, resource, &held).await?
            };
            holdings.extend(holding);
        }
        Ok(WhatCan {
            user: person,
            holdings,
        })
    }

    async fn holding(&self, user: i64, resource: Resource, held: &Held) -> Result<Option<Holding>> {
        let Some(role) = held.role else {
            return Ok(None);
        };
        let mut allowed = Vec::new();
        let mut denied = Vec::new();
        let applicable = catalogue::ACTIONS
            .iter()
            .filter(|definition| definition.ladder == resource.kind.ladder());
        for definition in applicable {
            let decision = self.authorize(user, definition.id, resource, held).await?;
            sort_into(
                definition,
                decision.allowed,
                &mut allowed,
                &mut denied,
                role.actions,
            );
        }
        Ok(Some(Holding {
            label: self.label(resource).await?,
            resource,
            role: role.name.to_owned(),
            allowed,
            denied,
        }))
    }

    async fn resources_of(&self, user: i64) -> Result<Vec<Resource>> {
        let spaces: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM wiki_spaces WHERE wiki_space_role(id, $1) > 0 ORDER BY id",
        )
        .bind(user)
        .fetch_all(&self.db)
        .await?;
        let projects: Vec<i64> = sqlx::query_scalar("SELECT visible_projects($1) ORDER BY 1")
            .bind(user)
            .fetch_all(&self.db)
            .await?;
        let collections: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM dav_collections WHERE owner_id = $1
             UNION
             SELECT collection_id FROM dav_shares
             WHERE user_id = $1 OR group_id IN (SELECT group_id FROM group_members WHERE user_id = $1)
             ORDER BY 1",
        )
        .bind(user)
        .fetch_all(&self.db)
        .await?;
        let calls: Vec<i64> =
            sqlx::query_scalar("SELECT id FROM call_rooms WHERE owner_id = $1 ORDER BY id")
                .bind(user)
                .fetch_all(&self.db)
                .await?;
        let mut all = vec![Resource::SYSTEM];
        all.extend(spaces.into_iter().map(Resource::space));
        all.extend(projects.into_iter().map(Resource::project));
        all.extend(collections.into_iter().map(|id| Resource {
            kind: Kind::Collection,
            id,
        }));
        all.extend(calls.into_iter().map(Resource::call));
        all.extend(self.plugin_resources_of(user).await?);
        Ok(all)
    }

    async fn person(&self, id: i64) -> Result<Person> {
        sqlx::query_as("SELECT id, username, display_name FROM users WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.db)
            .await?
            .ok_or(Error::NotFound)
    }

    pub async fn label(&self, resource: Resource) -> Result<String> {
        let sql = match resource.kind {
            Kind::System => return Ok("The whole cloud".to_owned()),
            Kind::Plugin => return self.plugin_label(resource.id).await,
            Kind::Space => "SELECT name FROM wiki_spaces WHERE id = $1",
            Kind::Page => "SELECT title FROM wiki_pages WHERE id = $1",
            Kind::Project => "SELECT name FROM projects WHERE id = $1",
            Kind::Collection => "SELECT display_name FROM dav_collections WHERE id = $1",
            Kind::Node => "SELECT name FROM nodes WHERE id = $1",
            Kind::Call => "SELECT title FROM call_rooms WHERE id = $1",
            Kind::Room | Kind::Mailbox => {
                return Ok(format!("{} {}", resource.kind.as_str(), resource.id));
            }
        };
        let label: Option<String> = sqlx::query_scalar(sql)
            .bind(resource.id)
            .fetch_optional(&self.db)
            .await?;
        label.ok_or(Error::NotFound)
    }
}

fn sort_into(
    definition: &ActionDef,
    allowed: bool,
    yes: &mut Vec<String>,
    no: &mut Vec<String>,
    role_actions: &[&str],
) {
    if allowed {
        yes.push(definition.id.to_owned());
    } else if role_actions.contains(&definition.id) {
        no.push(definition.id.to_owned());
    }
}
