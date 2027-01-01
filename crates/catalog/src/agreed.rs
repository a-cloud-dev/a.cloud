use std::collections::BTreeSet;

use acloud_api::{
    ComponentEdgeView, StoreChoice, StoreChoiceView, StoreConnectionView, StoreOfferView,
    StorePermission, StoreSubscription,
};
use acloud_apps::{ComponentEdge, ComponentSubscription};

use super::events;

pub struct Answer {
    pub revision: i64,
    pub permissions: BTreeSet<StorePermission>,
    pub connections: BTreeSet<ComponentEdge>,
    pub choices: Vec<StoreChoice>,
    pub subscriptions: BTreeSet<StoreSubscription>,
}

pub struct Agreed {
    pub(crate) revision: i64,
    pub(crate) permissions: BTreeSet<StorePermission>,
    pub(crate) connections: Vec<ComponentEdge>,
    pub(crate) subscriptions: Vec<ComponentSubscription>,
}

pub fn agreed(offer: &StoreOfferView, answer: Answer) -> Option<Agreed> {
    let shown = offer.permissions.iter().map(|view| &view.permission);
    let is_same = offer.blocked.is_none()
        && answer.revision == offer.revision
        && answer.permissions.iter().eq(shown.collect::<BTreeSet<_>>())
        && answer.connections == edges(&offer.connections)
        && answer
            .subscriptions
            .iter()
            .eq(events::available(&offer.subscriptions).collect::<BTreeSet<_>>());
    if !is_same {
        return None;
    }
    let chosen = chosen(&answer.choices, &offer.choices)?;
    Some(Agreed {
        revision: offer.revision,
        permissions: answer.permissions,
        connections: answer.connections.into_iter().chain(chosen).collect(),
        subscriptions: events::approved(&offer.subscriptions),
    })
}

pub(crate) fn edges(shown: &[StoreConnectionView]) -> BTreeSet<ComponentEdge> {
    shown.iter().map(|view| edge(&view.edge)).collect()
}

fn edge(shown: &ComponentEdgeView) -> ComponentEdge {
    ComponentEdge {
        consumer: shown.consumer.clone(),
        consumer_digest: shown.consumer_digest.clone(),
        interface: shown.interface.clone(),
        provider: shown.provider.clone(),
        provider_digest: shown.provider_digest.clone(),
    }
}

fn chosen(choices: &[StoreChoice], open: &[StoreChoiceView]) -> Option<Vec<ComponentEdge>> {
    let mut answered = BTreeSet::new();
    let mut picked = Vec::new();
    for choice in choices {
        let asked = open.iter().find(|one| one.interface == choice.interface)?;
        let mut candidates = asked.candidates.iter();
        let found = candidates.find(|view| view.edge.provider == choice.provider)?;
        if !answered.insert(&choice.interface) {
            return None;
        }
        picked.push(edge(&found.edge));
    }
    open.iter()
        .all(|one| !one.required || answered.contains(&one.interface))
        .then_some(picked)
}

#[cfg(test)]
mod tests {
    use acloud_api::StorePermissionView;

    use super::*;

    fn connection(interface: &str, provider: &str) -> StoreConnectionView {
        StoreConnectionView {
            name: provider.to_owned(),
            title: String::new(),
            hint: String::new(),
            is_changing: false,
            is_personal: false,
            edge: ComponentEdgeView {
                consumer: "notes".to_owned(),
                consumer_digest: "1".to_owned(),
                interface: interface.to_owned(),
                provider: provider.to_owned(),
                provider_digest: "2".to_owned(),
                export: interface.to_owned(),
                required: true,
            },
            is_new: false,
            is_turned_off: false,
        }
    }

    fn permission(capability: &str) -> StorePermission {
        StorePermission {
            capability: capability.to_owned(),
            resource: None,
        }
    }

    fn offer() -> StoreOfferView {
        StoreOfferView {
            registry_id: "shop".to_owned(),
            sha256: String::new(),
            revision: 7,
            permissions: vec![StorePermissionView {
                permission: permission("files"),
                title: String::new(),
                hint: String::new(),
                is_new: true,
                is_turned_off: false,
            }],
            connections: vec![connection("tasks", "board")],
            choices: vec![StoreChoiceView {
                interface: "people".to_owned(),
                required: true,
                candidates: vec![connection("people", "book"), connection("people", "team")],
            }],
            subscriptions: Vec::new(),
            is_asking_for_more: false,
            is_sending_personal_data: false,
            is_newly_taking_copies: false,
            turns_on: false,
            blocked: None,
            refused: None,
        }
    }

    fn choice(provider: &str) -> StoreChoice {
        StoreChoice {
            interface: "people".to_owned(),
            provider: provider.to_owned(),
        }
    }

    fn answer() -> Answer {
        Answer {
            revision: 7,
            permissions: BTreeSet::from([permission("files")]),
            connections: edges(&[connection("tasks", "board")]),
            choices: vec![choice("team")],
            subscriptions: BTreeSet::new(),
        }
    }

    #[test]
    fn a_full_answer_agrees_and_carries_the_chosen_app() {
        let agreed = agreed(&offer(), answer()).expect("the same as shown");

        let providers: Vec<&str> = agreed
            .connections
            .iter()
            .map(|edge| edge.provider.as_str())
            .collect();
        assert_eq!(providers, ["board", "team"]);
        assert_eq!(agreed.revision, 7);
    }

    #[test]
    fn an_answer_to_something_else_does_not_agree() {
        let less = Answer {
            permissions: BTreeSet::new(),
            ..answer()
        };
        let more = Answer {
            permissions: BTreeSet::from([permission("files"), permission("sql")]),
            ..answer()
        };
        let earlier = Answer {
            revision: 6,
            ..answer()
        };
        let unconnected = Answer {
            connections: BTreeSet::new(),
            ..answer()
        };
        for other in [less, more, earlier, unconnected] {
            assert!(agreed(&offer(), other).is_none());
        }
    }

    #[test]
    fn a_choice_is_made_once_and_only_among_what_was_offered() {
        let twice = vec![choice("book"), choice("team")];
        for choices in [Vec::new(), twice, vec![choice("stranger")]] {
            let other = Answer {
                choices,
                ..answer()
            };
            assert!(agreed(&offer(), other).is_none());
        }
    }

    #[test]
    fn nobody_agrees_to_what_is_blocked() {
        let blocked = StoreOfferView {
            blocked: Some("the publisher is not trusted yet".to_owned()),
            ..offer()
        };

        assert!(agreed(&blocked, answer()).is_none());
    }
}
