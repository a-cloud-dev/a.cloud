use std::collections::BTreeMap;

use super::Iam;
use super::evaluate::Decision;
use super::model::{Resource, Rule};
use crate::Client;
use acloud_base::Actor;
use acloud_base::audit::{Event, Outcome, note};
use acloud_base::refusals::Refusal;

pub(super) fn refusal(
    actor: Actor,
    action: &str,
    resource: Resource,
    decision: &Decision,
) -> Option<Refusal> {
    Some(Refusal {
        actor,
        action: action.to_owned(),
        kind: resource.kind.as_str(),
        object: resource.id,
        rule: Some(decision.denying_rule()?),
        reason: decision.summary(),
    })
}

impl Iam {
    pub(super) async fn record_rule(
        &self,
        (person, client): (i64, &Client),
        action: &str,
        rule: &Rule,
    ) {
        let mut details = BTreeMap::new();
        details.insert("effect".to_owned(), rule.effect.as_str().to_owned());
        details.insert("actions".to_owned(), rule.actions.join(","));
        details.insert("enabled".to_owned(), rule.enabled.to_string());
        let mut event = self
            .event(
                Some(person),
                action,
                Outcome::Ok,
                ("iam_rule", &rule.id.to_string(), &rule.name),
                details,
            )
            .await;
        event.ip.clone_from(&client.address);
        event.user_agent.clone_from(&client.agent);
        self.write(event).await;
    }

    async fn event(
        &self,
        actor: Option<i64>,
        action: &str,
        outcome: Outcome,
        object: (&str, &str, &str),
        details: BTreeMap<String, String>,
    ) -> Event {
        let actor_name = match actor {
            Some(id) => self.username(id).await.unwrap_or_default(),
            None => String::new(),
        };
        Event {
            actor_id: actor,
            actor_name,
            action: action.to_owned(),
            outcome,
            object_type: object.0.to_owned(),
            object_id: object.1.to_owned(),
            object_label: object.2.to_owned(),
            ip: String::new(),
            user_agent: String::new(),
            details,
        }
    }

    async fn username(&self, id: i64) -> Option<String> {
        let mut c = self.db.connection().await.ok()?;
        sqlx::query_scalar("SELECT username FROM users WHERE id = $1")
            .bind(id)
            .fetch_optional(&mut *c)
            .await
            .ok()
            .flatten()
    }

    async fn write(&self, event: Event) {
        if let Err(error) = note(&self.db, event).await {
            tracing::warn!(%error, "the access audit entry could not be written");
        }
    }
}
