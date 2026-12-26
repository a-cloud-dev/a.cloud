use acloud_base::audit::note;
use std::collections::BTreeMap;

use acloud_base::audit::{Event, Outcome};
use acloud_core::Cloud;

use super::login::Arrival;

pub struct Object {
    pub kind: &'static str,
    pub id: String,
    pub label: String,
}

impl Object {
    pub fn new(kind: &'static str, id: impl ToString, label: impl ToString) -> Self {
        Self {
            kind,
            id: id.to_string(),
            label: label.to_string(),
        }
    }

    pub fn user(id: i64, username: &str) -> Self {
        Self::new("user", id, username)
    }

    pub fn none() -> Self {
        Self::new("", "", "")
    }
}

pub struct Actor {
    pub id: Option<i64>,
    pub name: String,
}

impl Actor {
    pub fn known(id: i64, name: &str) -> Self {
        Self {
            id: Some(id),
            name: name.to_owned(),
        }
    }

    pub fn unknown() -> Self {
        Self {
            id: None,
            name: "unknown".to_owned(),
        }
    }
}

pub async fn record(
    cloud: &Cloud,
    arrival: &Arrival,
    actor: Actor,
    action: &str,
    outcome: Outcome,
    object: Object,
    details: &[(&str, &str)],
) {
    let event = Event {
        actor_id: actor.id,
        actor_name: actor.name,
        action: action.to_owned(),
        outcome,
        object_type: object.kind.to_owned(),
        object_id: object.id,
        object_label: object.label,
        ip: arrival.ip.clone(),
        user_agent: arrival.user_agent.clone(),
        details: details
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect::<BTreeMap<_, _>>(),
    };
    if let Err(error) = note(&cloud.base, event).await {
        tracing::error!(%error, action, "the audit log could not be written");
    }
}
