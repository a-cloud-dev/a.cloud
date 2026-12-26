use std::collections::HashSet;

use sqlx::PgExecutor;

use super::super::evaluate::matches_subject;
use super::super::model::{Effect, Rule};
use super::super::store::read_rules;
use super::{Key, PluginLens, names_plugins, parse_action};
use crate::Result;

const NO_RESOURCE: i64 = 0;

pub(crate) struct PluginRules(Vec<Rule>);

impl PluginRules {
    pub(crate) async fn load(db: impl PgExecutor<'_>) -> Result<Self> {
        let (_, mut rules) = read_rules(db).await?;
        rules.retain(|rule| rule.enabled && names_plugins(&rule.actions));
        Ok(Self(rules))
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn lens(&self, user: i64, groups: &[i64]) -> PluginLens {
        PluginLens {
            rules: self
                .0
                .iter()
                .filter(|rule| matches_subject(rule, user, groups))
                .cloned()
                .collect(),
        }
    }
}

pub(crate) enum Reach {
    Nowhere,
    Except(HashSet<i64>),
}

impl Reach {
    pub(crate) fn allows(&self, number: i64) -> bool {
        match self {
            Self::Nowhere => false,
            Self::Except(denied) => !denied.contains(&number),
        }
    }
}

#[derive(Default)]
pub(crate) struct Opened {
    pub plugins: Vec<String>,
    pub numbers: Vec<i64>,
}

impl PluginLens {
    pub(crate) fn opened(&self) -> Opened {
        let mut opened = Opened::default();
        for rule in self
            .rules
            .iter()
            .filter(|rule| rule.effect == Effect::Allow)
        {
            match rule.scope {
                Some(scope) => opened.numbers.push(scope.id),
                None => opened.plugins.extend(
                    rule.actions
                        .iter()
                        .filter_map(|id| parse_action(id))
                        .map(|(plugin, ..)| plugin.to_owned()),
                ),
            }
        }
        opened
    }

    pub(crate) fn reach(&self, plugin: &str, kind: &str, action: &str) -> Reach {
        let permits = |number| {
            let key = Key {
                number,
                plugin,
                kind,
            };
            self.permits(key, action, true)
        };
        if !permits(NO_RESOURCE) {
            return Reach::Nowhere;
        }
        Reach::Except(
            self.rules
                .iter()
                .filter_map(|rule| rule.scope.map(|scope| scope.id))
                .filter(|number| !permits(*number))
                .collect(),
        )
    }
}
