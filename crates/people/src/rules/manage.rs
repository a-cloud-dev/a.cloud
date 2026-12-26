use super::Iam;
use super::catalogue::{self, MANAGE};
use super::model::{Condition, Effect, Principal, Resource, Rule, RuleFields};
use super::naming::names_plugins;
use crate::{By, Client};
use acloud_base::{Error, Result};

const MAX_ACTIONS: usize = 32;

impl Iam {
    pub async fn list_rules(&self, by: &By<'_>) -> Result<Vec<Rule>> {
        self.manager(by).await?;
        self.load_rules().await
    }

    pub async fn create_rule(&self, by: &By<'_>, fields: &RuleFields) -> Result<Rule> {
        let (person, client) = self.manager(by).await?;
        let fields = self.validate(fields).await?;
        let rule = self.insert_rule(person, &fields).await?;
        self.invalidate();
        self.record_rule((person, client), "iam.rule.create", &rule)
            .await;
        Ok(rule)
    }

    pub async fn update_rule(&self, by: &By<'_>, id: i64, fields: &RuleFields) -> Result<Rule> {
        let (person, client) = self.manager(by).await?;
        let current = self
            .load_rules()
            .await?
            .into_iter()
            .find(|rule| rule.id == id)
            .ok_or(Error::NotFound)?;
        let rule = if current.builtin.is_some() {
            self.set_enabled(id, fields.enabled).await?
        } else {
            let fields = self.validate(fields).await?;
            self.replace_rule(id, &fields).await?
        };
        self.invalidate();
        self.record_rule((person, client), "iam.rule.update", &rule)
            .await;
        Ok(rule)
    }

    pub async fn delete_rule(&self, by: &By<'_>, id: i64) -> Result<()> {
        let (person, client) = self.manager(by).await?;
        let current = self
            .load_rules()
            .await?
            .into_iter()
            .find(|rule| rule.id == id)
            .ok_or(Error::NotFound)?;
        if current.builtin.is_some() {
            return Err(Error::Forbidden);
        }
        self.remove_rule(id).await?;
        self.invalidate();
        self.record_rule((person, client), "iam.rule.delete", &current)
            .await;
        Ok(())
    }

    pub async fn manager<'by>(&self, by: &'by By<'_>) -> Result<(i64, &'by Client)> {
        let By::Person(ctx, client) = by else {
            return Err(Error::Forbidden);
        };
        let person = ctx.require_person()?;
        self.require(person, MANAGE, Resource::SYSTEM).await?;
        ctx.require(&mut *self.db.connection().await?, MANAGE)
            .await?;
        Ok((person, client))
    }

    async fn validate(&self, fields: &RuleFields) -> Result<RuleFields> {
        let name = fields.name.trim();
        if name.is_empty() || name.chars().count() > 120 {
            return Err(Error::invalid("name", "use 1 to 120 characters"));
        }
        if fields.description.chars().count() > 1000 {
            return Err(Error::invalid("description", "use at most 1000 characters"));
        }
        let mut actions = fields.actions.clone();
        actions.sort();
        actions.dedup();
        if actions.is_empty() || actions.len() > MAX_ACTIONS {
            return Err(Error::invalid("actions", "list between 1 and 32 actions"));
        }
        let ladder = if names_plugins(&actions) {
            let mut c = self.db.connection().await?;
            self.targets
                .check(&mut c, &actions, fields.effect, fields.scope)
                .await?
        } else {
            let ladder = check_actions(&actions, fields.effect)?;
            if fields.scope.is_some() {
                return Err(Error::invalid(
                    "scope",
                    "only rules for the things of an app name one",
                ));
            }
            ladder
        };
        if let Some(principal) = fields.principal {
            self.check_principal(principal).await?;
        }
        check_condition(&fields.condition, ladder, fields.effect)?;
        Ok(RuleFields {
            name: name.to_owned(),
            actions,
            ..fields.clone()
        })
    }

    async fn check_principal(&self, principal: Principal) -> Result<()> {
        let table = match principal {
            Principal::User(_) => "users",
            Principal::Group(_) => "groups",
        };
        if self.exists(table, principal.id()).await? {
            Ok(())
        } else {
            Err(Error::invalid(
                "principal",
                "the user or group does not exist",
            ))
        }
    }
}

fn check_actions(actions: &[String], effect: Effect) -> Result<super::model::Ladder> {
    let mut ladder = None;
    for id in actions {
        let definition = catalogue::action(id)
            .ok_or_else(|| Error::invalid("actions", format!("{id} is not an action")))?;
        if effect == Effect::Allow && !definition.grantable {
            return Err(Error::invalid(
                "actions",
                format!("{id} cannot be granted by a rule"),
            ));
        }
        if ladder.is_some_and(|seen| seen != definition.ladder) {
            return Err(Error::invalid("actions", "use actions of one app per rule"));
        }
        ladder = Some(definition.ladder);
    }
    ladder.ok_or_else(|| Error::invalid("actions", "list at least one action"))
}

fn check_condition(
    condition: &Condition,
    ladder: super::model::Ladder,
    effect: Effect,
) -> Result<()> {
    let Condition::RoleBelow(role) = condition else {
        return Ok(());
    };
    if effect == Effect::Allow {
        return Err(Error::invalid(
            "condition",
            "only deny rules take a condition",
        ));
    }
    if catalogue::role(ladder, role).is_none() {
        return Err(Error::invalid(
            "condition",
            format!("{role} is not a role of this app"),
        ));
    }
    Ok(())
}
