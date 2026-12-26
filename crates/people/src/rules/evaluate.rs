use sqlx::PgConnection;

use super::Iam;
use super::catalogue::{self, ActionDef, RoleDef};
use super::held::Held;
use super::model::{Condition, Effect, Principal, Resource, Rule};
use acloud_base::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Grant,
    Role,
    Rule,
}

impl Source {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Grant => "grant",
            Self::Role => "role",
            Self::Rule => "rule",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    Deny,
    Info,
}

impl Verdict {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
            Self::Info => "info",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub source: Source,
    pub verdict: Verdict,
    pub detail: String,
    pub rule: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub allowed: bool,
    pub hidden: bool,
    pub role: Option<String>,
    pub steps: Vec<Step>,
}

impl Decision {
    pub fn denying_rule(&self) -> Option<i64> {
        self.steps
            .iter()
            .find(|step| step.verdict == Verdict::Deny && step.source == Source::Rule)
            .and_then(|step| step.rule)
    }

    pub fn summary(&self) -> String {
        let last = self
            .steps
            .iter()
            .rev()
            .find(|step| step.verdict != Verdict::Info);
        match (self.allowed, self.hidden, last) {
            (true, _, Some(step)) | (false, false, Some(step)) => step.detail.clone(),
            (false, true, _) => "the account has no access to this resource".to_owned(),
            (_, _, None) => "no role or rule grants this action".to_owned(),
        }
    }
}

pub fn step(source: Source, verdict: Verdict, detail: String, rule: Option<i64>) -> Step {
    Step {
        source,
        verdict,
        detail,
        rule,
    }
}

pub fn applies_to(rule: &Rule, action: &str, resource: Resource) -> bool {
    rule.enabled
        && rule.actions.iter().any(|candidate| candidate == action)
        && rule.scope.is_none_or(|scope| scope == resource)
}

fn condition_met(condition: &Condition, role: Option<&RoleDef>) -> bool {
    match (condition, role) {
        (Condition::Always, _) | (Condition::RoleBelow(_), None) => true,
        (Condition::RoleBelow(name), Some(role)) => {
            catalogue::role(role.ladder, name).is_some_and(|threshold| role.level < threshold.level)
        }
    }
}

pub struct Target<'a> {
    pub action: &'a str,
    pub grantable: bool,
    pub role: Option<&'a RoleDef>,
}

fn describe(rule: &Rule) -> String {
    format!("the rule \"{}\"", rule.name)
}

#[derive(Clone, Copy)]
pub(super) struct Subject<'a> {
    pub user: i64,
    pub groups: &'a [i64],
}

impl Iam {
    pub(super) async fn authorize(
        &self,
        user: i64,
        action: &str,
        resource: Resource,
        held: &Held,
    ) -> Result<Decision> {
        if held.role.is_none() {
            let nobody = Subject { user, groups: &[] };
            return self.judge(&[], nobody, action, resource, held);
        }
        let rules = self.rules_snapshot().await?;
        let relevant: Vec<&Rule> = rules
            .iter()
            .filter(|rule| applies_to(rule, action, resource))
            .collect();
        let groups = self.groups_for(user, &relevant).await?;
        let subject = Subject {
            user,
            groups: &groups,
        };
        self.judge(&relevant, subject, action, resource, held)
    }

    pub(super) fn judge(
        &self,
        rules: &[&Rule],
        subject: Subject<'_>,
        action: &str,
        resource: Resource,
        held: &Held,
    ) -> Result<Decision> {
        self.counters().check();
        let definition = catalogue::action(action)
            .filter(|definition| definition.ladder == resource.kind.ladder())
            .ok_or_else(|| {
                Error::invalid("action", "this action does not apply to the resource")
            })?;
        let Some(role) = held.role else {
            return Ok(no_grant());
        };
        let matching: Vec<&Rule> = rules
            .iter()
            .copied()
            .filter(|rule| applies_to(rule, definition.id, resource))
            .filter(|rule| matches_subject(rule, subject.user, subject.groups))
            .collect();
        let (allowed, steps) = resolve(&matching, definition, role, held.bits);
        Ok(Decision {
            allowed,
            hidden: false,
            role: Some(role.name.to_owned()),
            steps,
        })
    }

    pub(super) async fn groups_for(&self, user: i64, candidates: &[&Rule]) -> Result<Vec<i64>> {
        if !names_a_group(candidates) {
            return Ok(Vec::new());
        }
        let mut c = self.db.connection().await?;
        self.groups_on(&mut c, user, candidates).await
    }

    pub(super) async fn groups_on(
        &self,
        c: &mut PgConnection,
        user: i64,
        candidates: &[&Rule],
    ) -> Result<Vec<i64>> {
        if !names_a_group(candidates) {
            return Ok(Vec::new());
        }
        self.counters().lookup();
        Ok(
            sqlx::query_scalar("SELECT group_id FROM group_members WHERE user_id = $1")
                .bind(user)
                .fetch_all(c)
                .await?,
        )
    }
}

fn names_a_group(candidates: &[&Rule]) -> bool {
    candidates
        .iter()
        .any(|rule| matches!(rule.principal, Some(Principal::Group(_))))
}

fn no_grant() -> Decision {
    Decision {
        allowed: false,
        hidden: true,
        role: None,
        steps: vec![step(
            Source::Grant,
            Verdict::Deny,
            "no grant gives this account access".to_owned(),
            None,
        )],
    }
}

pub fn matches_subject(rule: &Rule, user: i64, groups: &[i64]) -> bool {
    match rule.principal {
        None => true,
        Some(Principal::User(id)) => id == user,
        Some(Principal::Group(id)) => groups.contains(&id),
    }
}

pub(super) fn resolve(
    matching: &[&Rule],
    definition: &ActionDef,
    role: &RoleDef,
    bits: Option<i32>,
) -> (bool, Vec<Step>) {
    let target = Target {
        action: definition.id,
        grantable: definition.grantable,
        role: Some(role),
    };
    apply_rules(matching, &target, base_step(role, definition, bits))
}

pub fn apply_rules(
    matching: &[&Rule],
    target: &Target<'_>,
    base: (bool, Step),
) -> (bool, Vec<Step>) {
    let mut ordered: Vec<&Rule> = matching
        .iter()
        .copied()
        .filter(|rule| rule.actions.iter().any(|action| action == target.action))
        .collect();
    ordered.sort_by_key(|rule| (rule.effect == Effect::Deny, rule.id));
    let (mut allowed, first) = base;
    let mut steps = vec![first];
    for rule in ordered {
        if let Some(next) = apply(rule, target, allowed) {
            allowed = next.verdict == Verdict::Allow;
            steps.push(next);
        }
    }
    (allowed, steps)
}

fn base_step(role: &RoleDef, definition: &ActionDef, bits: Option<i32>) -> (bool, Step) {
    let allowed = bits.map_or_else(
        || role.actions.contains(&definition.id),
        |bits| bits & definition.bit != 0,
    );
    let verdict = if allowed {
        Verdict::Allow
    } else {
        Verdict::Deny
    };
    let detail = format!(
        "the {} role \"{}\" {} {}",
        role.ladder.label(),
        role.name,
        if allowed {
            "includes"
        } else {
            "does not include"
        },
        definition.id
    );
    (allowed, step(Source::Role, verdict, detail, None))
}

fn apply(rule: &Rule, target: &Target<'_>, allowed: bool) -> Option<Step> {
    match rule.effect {
        Effect::Allow if target.grantable && !allowed => Some(step(
            Source::Rule,
            Verdict::Allow,
            format!("{} grants {}", describe(rule), target.action),
            Some(rule.id),
        )),
        Effect::Deny if condition_met(&rule.condition, target.role) => Some(step(
            Source::Rule,
            Verdict::Deny,
            format!("{} denies {}", describe(rule), target.action),
            Some(rule.id),
        )),
        _ => None,
    }
}
