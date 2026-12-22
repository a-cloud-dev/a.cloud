use std::collections::HashSet;

use sqlx::PgPool;

use super::super::evaluate::matches_subject;
use super::super::model::Rule;
use super::super::store::read_rules;
use super::{Key, PluginLens, names_plugins};
use crate::Result;

const NO_RESOURCE: i64 = 0;

pub(crate) struct PluginRules(Vec<Rule>);

impl PluginRules {
    pub(crate) async fn load(db: &PgPool) -> Result<Self> {
        let mut rules = read_rules(db).await?;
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

impl PluginLens {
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
