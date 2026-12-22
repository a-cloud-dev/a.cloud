use acloud_api as api;
use acloud_core::iam::catalogue::{ACTIONS, roles_of};
use acloud_core::iam::{
    Condition, Decision, Effect, Explanation, Holding, Kind, Ladder, PluginKind, Principal,
    Resource, Rule, RuleFields, WhatCan, WhoCan,
};
use acloud_core::{Error, Result};

pub fn catalogue(plugins: &[PluginKind]) -> api::IamCatalogueView {
    let mut apps: Vec<api::IamAppView> = Ladder::ALL
        .into_iter()
        .map(|ladder| api::IamAppView {
            app: ladder.as_str().to_owned(),
            label: ladder.label().to_owned(),
            resource_kinds: Kind::ALL
                .into_iter()
                .filter(|kind| kind.ladder() == ladder)
                .map(|kind| kind.as_str().to_owned())
                .collect(),
            roles: roles_of(ladder)
                .map(|role| api::IamRoleView {
                    name: role.name.to_owned(),
                    level: role.level,
                    summary: role.summary.to_owned(),
                    actions: role.actions.iter().map(|a| (*a).to_owned()).collect(),
                })
                .collect(),
        })
        .collect();
    apps.extend(plugins.iter().map(plugin_app));
    let mut actions: Vec<api::IamActionView> = ACTIONS
        .iter()
        .map(|action| api::IamActionView {
            id: action.id.to_owned(),
            app: action.ladder.as_str().to_owned(),
            area: action.area.to_owned(),
            summary: action.summary.to_owned(),
            grantable: action.grantable,
        })
        .collect();
    actions.extend(plugins.iter().flat_map(plugin_actions));
    api::IamCatalogueView { apps, actions }
}

fn plugin_app_id(found: &PluginKind) -> String {
    format!("plugin:{}:{}", found.plugin, found.kind)
}

fn plugin_app(found: &PluginKind) -> api::IamAppView {
    let id = plugin_app_id(found);
    let roles = (1..)
        .zip(&found.roles)
        .map(|(level, (name, actions))| api::IamRoleView {
            name: name.clone(),
            level,
            summary: String::new(),
            actions: actions
                .iter()
                .map(|action| format!("{id}:{action}"))
                .collect(),
        });
    api::IamAppView {
        label: format!("{}: {}", found.plugin, found.kind),
        resource_kinds: vec![Kind::Plugin.as_str().to_owned()],
        roles: roles.collect(),
        app: id,
    }
}

fn plugin_actions(found: &PluginKind) -> impl Iterator<Item = api::IamActionView> + '_ {
    let app = plugin_app_id(found);
    found.actions.iter().map(move |action| api::IamActionView {
        id: format!("{app}:{action}"),
        app: app.clone(),
        area: found.kind.clone(),
        summary: action.clone(),
        grantable: false,
    })
}

pub fn option((resource, label): &(Resource, String)) -> api::IamResourceOption {
    api::IamResourceOption {
        kind: resource.kind.as_str().to_owned(),
        id: resource.id,
        label: label.clone(),
    }
}

fn resource_ref(resource: Resource) -> api::IamResourceRef {
    api::IamResourceRef {
        kind: resource.kind.as_str().to_owned(),
        id: resource.id,
    }
}

pub fn resource(reference: &api::IamResourceRef) -> Result<Resource> {
    let kind = Kind::parse(&reference.kind)
        .ok_or_else(|| Error::invalid("resource", "use system, space, page or project"))?;
    Ok(Resource {
        kind,
        id: reference.id,
    })
}

pub fn rule(rule: &Rule) -> api::IamRuleView {
    let (condition, condition_role) = match &rule.condition {
        Condition::Always => ("always", None),
        Condition::RoleBelow(role) => ("role_below", Some(role.clone())),
    };
    api::IamRuleView {
        id: rule.id,
        name: rule.name.clone(),
        description: rule.description.clone(),
        effect: rule.effect.as_str().to_owned(),
        actions: rule.actions.clone(),
        principal: rule.principal.map(|p| api::IamPrincipalView {
            kind: p.kind().to_owned(),
            id: p.id(),
        }),
        scope: rule.scope.map(resource_ref),
        condition: condition.to_owned(),
        condition_role,
        enabled: rule.enabled,
        built_in: rule.builtin.is_some(),
        builtin_key: rule.builtin.clone(),
        created_at: rule.created_at,
        updated_at: rule.updated_at,
    }
}

pub fn rule_fields(input: &api::IamRuleRequest) -> Result<RuleFields> {
    let condition = match (input.condition.as_str(), &input.condition_role) {
        ("always", None) => Condition::Always,
        ("role_below", Some(role)) => Condition::RoleBelow(role.clone()),
        _ => {
            return Err(Error::invalid(
                "condition",
                "use always, or role_below with a role",
            ));
        }
    };
    let principal = input
        .principal
        .as_ref()
        .map(|p| Principal::parse(&p.kind, p.id))
        .transpose()?;
    let scope = input.scope.as_ref().map(resource).transpose()?;
    Ok(RuleFields {
        name: input.name.clone(),
        description: input.description.clone().unwrap_or_default(),
        effect: Effect::parse(&input.effect)?,
        actions: input.actions.clone(),
        principal,
        scope,
        condition,
        enabled: input.enabled,
    })
}

pub fn decision(decision: &Decision) -> api::IamDecisionView {
    api::IamDecisionView {
        allowed: decision.allowed,
        hidden: decision.hidden,
        role: decision.role.clone(),
        summary: decision.summary(),
        steps: decision
            .steps
            .iter()
            .map(|step| api::IamStepView {
                source: step.source.as_str().to_owned(),
                verdict: step.verdict.as_str().to_owned(),
                detail: step.detail.clone(),
                rule_id: step.rule,
            })
            .collect(),
    }
}

pub fn person(person: &acloud_core::iam::Person) -> api::Person {
    api::Person {
        id: person.id,
        username: person.username.clone(),
        display_name: person.display_name.clone(),
    }
}

pub fn explanation(found: &Explanation) -> api::IamAccessCheckView {
    api::IamAccessCheckView {
        user: person(&found.user),
        resource: resource_ref(found.resource),
        resource_label: found.label.clone(),
        action: found.action.clone(),
        decision: decision(&found.decision),
    }
}

pub fn who_can(entry: &WhoCan) -> api::IamWhoCanEntry {
    api::IamWhoCanEntry {
        user: person(&entry.person),
        decision: decision(&entry.decision),
    }
}

fn holding(holding: &Holding) -> api::IamHoldingView {
    api::IamHoldingView {
        resource: resource_ref(holding.resource),
        label: holding.label.clone(),
        role: holding.role.clone(),
        allowed: holding.allowed.clone(),
        denied: holding.denied.clone(),
    }
}

pub fn what_can(found: &WhatCan) -> api::IamWhatCanView {
    api::IamWhatCanView {
        user: person(&found.user),
        holdings: found.holdings.iter().map(holding).collect(),
    }
}
