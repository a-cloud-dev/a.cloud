use std::collections::BTreeMap;

use super::evaluate::Decision;
use super::model::{Resource, Rule};
use crate::By;
use acloud_base::audit::{Outcome, record};
use acloud_base::refusals::Refusal;
use acloud_base::{Actor, Result, Tx};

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

pub(super) async fn record_rules(
    tx: &mut Tx,
    by: &By<'_>,
    action: &str,
    rules: &[&Rule],
) -> Result<()> {
    let event = |rule: &&Rule| {
        by.event(action, Outcome::Ok)
            .about("iam_rule", &rule.id.to_string(), &rule.name)
            .with(BTreeMap::from([
                ("effect".to_owned(), rule.effect.as_str().to_owned()),
                ("actions".to_owned(), rule.actions.join(",")),
                ("enabled".to_owned(), rule.enabled.to_string()),
            ]))
    };
    let events: Vec<_> = rules.iter().map(event).collect();
    record(tx, &events).await
}
