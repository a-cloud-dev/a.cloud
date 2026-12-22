use super::Iam;
use super::catalogue::{self, MANAGE};
use super::model::{Condition, Effect, Kind, Principal, Resource, Rule, RuleFields};
use super::plugin;
use crate::{Error, Result};

const MAX_ACTIONS: usize = 32;

impl Iam {
    pub async fn list_rules(&self, actor: i64) -> Result<Vec<Rule>> {
        self.require(actor, MANAGE, Resource::SYSTEM).await?;
        self.load_rules().await
    }

    pub async fn create_rule(&self, actor: i64, fields: &RuleFields) -> Result<Rule> {
        self.require(actor, MANAGE, Resource::SYSTEM).await?;
        let fields = self.validate(fields).await?;
        let rule = self.insert_rule(actor, &fields).await?;
        self.invalidate();
        self.record_rule(actor, "iam.rule.create", &rule).await;
        Ok(rule)
    }

    pub async fn update_rule(&self, actor: i64, id: i64, fields: &RuleFields) -> Result<Rule> {
        self.require(actor, MANAGE, Resource::SYSTEM).await?;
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
        self.record_rule(actor, "iam.rule.update", &rule).await;
        Ok(rule)
    }

    pub async fn delete_rule(&self, actor: i64, id: i64) -> Result<()> {
        self.require(actor, MANAGE, Resource::SYSTEM).await?;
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
        self.record_rule(actor, "iam.rule.delete", &current).await;
        Ok(())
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
        let ladder = if plugin::names_plugins(&actions) {
            self.check_plugin_rule(&actions, fields.effect, fields.scope)
                .await?
        } else {
            let ladder = check_actions(&actions, fields.effect)?;
            if let Some(scope) = fields.scope {
                self.check_scope(scope, ladder).await?;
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

    async fn check_scope(&self, scope: Resource, ladder: super::model::Ladder) -> Result<()> {
        let table = match scope.kind {
            Kind::Space => "wiki_spaces",
            Kind::Page => "wiki_pages",
            Kind::Project => "projects",
            Kind::Collection => "dav_collections",
            Kind::Call => "call_rooms",
            Kind::System | Kind::Room | Kind::Mailbox | Kind::Node | Kind::Plugin => {
                return Err(Error::invalid("scope", "use a space, page or project"));
            }
        };
        if scope.kind.ladder() != ladder {
            return Err(Error::invalid("scope", "the scope belongs to another app"));
        }
        if self.exists(table, scope.id).await? {
            Ok(())
        } else {
            Err(Error::invalid("scope", "the scope does not exist"))
        }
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
