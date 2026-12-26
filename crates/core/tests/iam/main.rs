#![expect(dead_code, clippy::expect_used)]

#[path = "../it/common.rs"]
mod common;
mod kit;

mod administer;
mod agents;
mod agents_by;
mod audit;
mod coverage;
mod escalation;
mod explainer;
mod files;
mod guests;
mod lens;
mod links;
mod migration;
mod nodes;
mod performance;
mod restrict;
mod sharing;

use acloud_core::iam::{Condition, Effect, Principal, Resource, Rule, RuleFields};

pub fn deny(name: &str, actions: &[&str]) -> RuleFields {
    RuleFields {
        name: name.to_owned(),
        description: String::new(),
        effect: Effect::Deny,
        actions: actions.iter().map(|a| (*a).to_owned()).collect(),
        principal: None,
        scope: None,
        condition: Condition::Always,
        enabled: true,
    }
}

pub fn allow(name: &str, actions: &[&str], principal: Principal) -> RuleFields {
    RuleFields {
        effect: Effect::Allow,
        principal: Some(principal),
        ..deny(name, actions)
    }
}

pub fn scoped(fields: RuleFields, scope: Resource) -> RuleFields {
    RuleFields {
        scope: Some(scope),
        ..fields
    }
}

pub async fn rule(cloud: &acloud_core::Cloud, admin: i64, fields: &RuleFields) -> Rule {
    cloud
        .iam
        .create_rule(&cloud.by(admin), fields)
        .await
        .expect("rule")
}
