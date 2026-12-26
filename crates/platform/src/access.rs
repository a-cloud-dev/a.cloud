use acloud_core::capabilities::{
    AccessiblePage, ActorKind, Capabilities, Grantee, Invocation, Level, LogLine, Member,
    PeopleAsked, PeoplePage, Resource, ResourceShare, SettingValue, identity, peers,
};
use acloud_runtime::{Fault, Val};

use crate::convert::{
    case, field, list, malformed, optional, optional_text, record, string, strings, text, texts,
};
use crate::fault;

pub(crate) async fn identity(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("current", []) => {
            let mut c = capabilities.connection().await.map_err(fault)?;
            let actor = identity::actor(&mut c, invocation).await.map_err(fault)?;
            let kind = match actor.kind {
                ActorKind::User => "user",
                ActorKind::Service => "service",
            };
            Ok(Some(record(vec![
                ("id", string(actor.id)),
                ("account", optional(actor.account.map(string))),
                ("display-name", string(actor.display_name)),
                ("language", optional(actor.language.map(string))),
                ("time-zone", optional(actor.time_zone.map(string))),
                ("kind", Val::Enum(kind.into())),
            ])))
        }
        ("lookup", [ids]) => {
            let mut c = capabilities.connection().await.map_err(fault)?;
            let people = identity::people(&mut c, invocation, &texts(ids)?)
                .await
                .map_err(fault)?;
            Ok(Some(Val::List(
                people
                    .into_iter()
                    .map(|person| {
                        record(vec![
                            ("id", string(person.id)),
                            ("display-name", string(person.display_name)),
                        ])
                    })
                    .collect(),
            )))
        }
        _ => Err(malformed()),
    }
}

fn grantee(value: &Val) -> Result<Grantee, Fault> {
    let Val::Variant(name, payload) = value else {
        return Err(malformed());
    };
    let Some(id) = payload else {
        return match name.as_str() {
            "everyone" => Ok(Grantee::Everyone),
            _ => Err(malformed()),
        };
    };
    let id = text(id)?.parse().map_err(|_| malformed())?;
    match name.as_str() {
        "user" => Ok(Grantee::User(id)),
        "group" => Ok(Grantee::Group(id)),
        _ => Err(malformed()),
    }
}

fn member(value: &Val) -> Result<Member, Fault> {
    Ok(Member {
        grantee: grantee(field(value, "grantee")?)?,
        actions: texts(field(value, "actions")?)?,
    })
}

fn entry(share: ResourceShare) -> Val {
    let grantee = match share.grantee {
        Grantee::User(id) => case("user", string(id.to_string())),
        Grantee::Group(id) => case("group", string(id.to_string())),
        Grantee::Everyone => Val::Variant("everyone".to_owned(), None),
    };
    record(vec![
        ("id", Val::S64(share.id)),
        ("grantee", grantee),
        ("actions", strings(&share.actions)),
    ])
}

pub(crate) async fn authorization(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match function {
        "register" | "register-shared" | "transfer" | "unregister" => {
            ownership(capabilities, invocation, function, args).await
        }
        "accessible" | "allowed" | "people" => {
            listing(capabilities, invocation, function, args).await
        }
        _ => sharing(capabilities, invocation, function, args).await,
    }
}

fn resource(target: &Val) -> Result<Resource, Fault> {
    Ok(Resource {
        owner: text(field(target, "owner")?)?.to_owned(),
        kind: text(field(target, "kind")?)?.to_owned(),
        id: text(field(target, "id")?)?.to_owned(),
    })
}

async fn ownership(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let outcome = match (function, args) {
        ("register", [kind, id]) => {
            capabilities
                .resources
                .register(invocation, text(kind)?, text(id)?)
                .await
        }
        ("register-shared", [kind, id, members]) => {
            let members = list(members)?
                .iter()
                .map(member)
                .collect::<Result<Vec<_>, Fault>>()?;
            capabilities
                .resources
                .register_shared(invocation, text(kind)?, text(id)?, &members)
                .await
        }
        ("transfer", [kind, id, owner]) => {
            let owner = text(owner)?.parse().map_err(|_| malformed())?;
            capabilities
                .resources
                .transfer(invocation, text(kind)?, text(id)?, owner)
                .await
        }
        ("unregister", [kind, id]) => {
            capabilities
                .resources
                .unregister(invocation, text(kind)?, text(id)?)
                .await
        }
        _ => return Err(malformed()),
    };
    outcome.map_err(fault)?;
    Ok(None)
}

async fn sharing(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("my-actions", [target]) => capabilities
            .resources
            .my_actions(invocation, &resource(target)?)
            .await
            .map(|held| Some(strings(&held)))
            .map_err(fault),
        ("check", [target, action]) => {
            let resource = resource(target)?;
            let holds = capabilities
                .resources
                .check(invocation, &resource, text(action)?)
                .await
                .map_err(fault)?;
            Ok(Some(Val::Bool(holds)))
        }
        ("grant", [kind, id, recipient, actions]) => {
            let (kind, id, to) = (text(kind)?, text(id)?, grantee(recipient)?);
            let share = capabilities
                .resources
                .share(invocation, kind, id, to, &texts(actions)?)
                .await
                .map_err(fault)?;
            Ok(Some(entry(share)))
        }
        ("grants", [kind, id]) => {
            let shares = capabilities
                .resources
                .shares(invocation, text(kind)?, text(id)?)
                .await
                .map_err(fault)?;
            Ok(Some(Val::List(shares.into_iter().map(entry).collect())))
        }
        ("revoke", [Val::S64(share)]) => {
            capabilities
                .resources
                .revoke_share(invocation, *share)
                .await
                .map_err(fault)?;
            Ok(None)
        }
        _ => Err(malformed()),
    }
}

fn resource_page(page: AccessiblePage) -> Val {
    let resources = page
        .resources
        .into_iter()
        .map(|found| {
            record(vec![
                ("id", string(found.id)),
                ("actions", strings(&found.actions)),
            ])
        })
        .collect();
    record(vec![
        ("resources", Val::List(resources)),
        ("next", optional(page.next.map(string))),
    ])
}

fn people_page(page: PeoplePage) -> Val {
    let people = page
        .people
        .into_iter()
        .map(|found| {
            record(vec![
                ("person", string(found.person)),
                ("actions", strings(&found.actions)),
            ])
        })
        .collect();
    record(vec![
        ("people", Val::List(people)),
        ("next", optional(page.next.map(string))),
    ])
}

async fn listing(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("accessible", [kind, action, after, Val::U32(limit)]) => {
            let limit = usize::try_from(*limit).map_err(|_| malformed())?;
            let (kind, action) = (text(kind)?, text(action)?);
            let page = capabilities
                .resources
                .accessible(invocation, kind, action, optional_text(after)?, limit)
                .await
                .map_err(fault)?;
            Ok(Some(resource_page(page)))
        }
        ("people", [kind, id, action, after, Val::U32(limit)]) => {
            let asked = PeopleAsked {
                kind: text(kind)?,
                id: text(id)?,
                action: optional_text(action)?,
                after: optional_text(after)?,
                limit: usize::try_from(*limit).map_err(|_| malformed())?,
            };
            let page = capabilities.resources.people_of(invocation, asked).await;
            Ok(Some(people_page(page.map_err(fault)?)))
        }
        ("allowed", [kind, id, action, people]) => {
            let (kind, id, action) = (text(kind)?, text(id)?, text(action)?);
            let people = capabilities
                .resources
                .allowed(invocation, kind, id, action, &texts(people)?)
                .await
                .map_err(fault)?;
            Ok(Some(Val::List(people.into_iter().map(string).collect())))
        }
        _ => Err(malformed()),
    }
}

pub(crate) async fn config(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let ("get", [name]) = (function, args) else {
        return Err(malformed());
    };
    let found = capabilities
        .settings
        .get(invocation, text(name)?)
        .await
        .map_err(fault)?;
    Ok(Some(optional(found.map(|value| match value {
        SettingValue::Text(text) => case("text", string(text)),
        SettingValue::Integer(number) => case("integer", Val::S64(number)),
        SettingValue::Boolean(flag) => case("boolean", Val::Bool(flag)),
    }))))
}

pub(crate) async fn peers(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let ("is-installed", [plugin]) = (function, args) else {
        return Err(malformed());
    };
    let mut c = capabilities.connection().await.map_err(fault)?;
    let found = peers::is_installed(&mut c, invocation, text(plugin)?)
        .await
        .map_err(fault)?;
    Ok(Some(Val::Bool(found)))
}

fn level(value: &Val) -> Result<Level, Fault> {
    match value {
        Val::Enum(name) => match name.as_str() {
            "debug" => Ok(Level::Debug),
            "info" => Ok(Level::Info),
            "warn" => Ok(Level::Warn),
            "error" => Ok(Level::Error),
            _ => Err(malformed()),
        },
        _ => Err(malformed()),
    }
}

pub(crate) fn log(
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let ("write", [severity, message, fields]) = (function, args) else {
        return Err(malformed());
    };
    let fields = list(fields)?
        .iter()
        .map(|field| match field {
            Val::Tuple(pair) => match pair.as_slice() {
                [key, value] => Ok((text(key)?.to_owned(), text(value)?.to_owned())),
                _ => Err(malformed()),
            },
            _ => Err(malformed()),
        })
        .collect::<Result<Vec<_>, Fault>>()?;
    LogLine::new(text(message)?, &fields).write(invocation, level(severity)?);
    Ok(None)
}
