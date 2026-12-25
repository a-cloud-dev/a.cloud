use std::collections::BTreeMap;

use super::Iam;
use super::catalogue::{self, ActionDef};
use super::evaluate::{matches_subject, resolve};
use super::held::Held;
use super::model::Rule;
use crate::Result;

const NODE_PREFIX: &str = "files.node.";

#[derive(Clone, Default)]
pub struct FileLens {
    rules: Vec<Rule>,
}

fn node_actions() -> impl Iterator<Item = &'static ActionDef> {
    catalogue::ACTIONS
        .iter()
        .filter(|definition| definition.id.starts_with(NODE_PREFIX))
}

impl FileLens {
    pub fn is_plain(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn effective(&self, bits: i32) -> i32 {
        if self.is_plain() {
            return bits;
        }
        let held = Held::files(bits);
        let Some(role) = held.role else {
            return 0;
        };
        let rules: Vec<&Rule> = self.rules.iter().collect();
        node_actions()
            .filter(|definition| resolve(&rules, definition, role, Some(bits)).0)
            .fold(0, |granted, definition| granted | definition.bit)
    }
}

impl Iam {
    pub async fn file_lens(&self, user: i64) -> Result<FileLens> {
        Ok(self
            .file_lenses(&[user])
            .await?
            .remove(&user)
            .unwrap_or_default())
    }

    pub(crate) async fn file_lenses(&self, users: &[i64]) -> Result<BTreeMap<i64, FileLens>> {
        let snapshot = self.rules_snapshot().await?;
        let relevant: Vec<&Rule> = snapshot
            .iter()
            .filter(|rule| {
                rule.enabled
                    && rule.scope.is_none()
                    && rule
                        .actions
                        .iter()
                        .any(|action| action.starts_with(NODE_PREFIX))
            })
            .collect();
        let groups = self.groups_of(users, &relevant).await?;
        Ok(users
            .iter()
            .map(|user| {
                let own = groups.get(user).map_or(&[][..], Vec::as_slice);
                let rules = relevant
                    .iter()
                    .filter(|rule| matches_subject(rule, *user, own))
                    .map(|rule| (*rule).clone())
                    .collect();
                (*user, FileLens { rules })
            })
            .collect())
    }
}
