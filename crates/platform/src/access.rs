use crate::{Host, PlatformTransaction};
use acloud_rights::Call as Invocation;
use acloud_rights::resources::{
    AccessiblePage, Grantee, Member, PeopleAsked, PeoplePage, Resource, ResourceShare, Resources,
    Shared, Write,
};
use acloud_runtime::{Fault, Val};

use crate::convert::{
    case, field, list, malformed, optional, optional_text, record, string, strings, text, texts,
};
use crate::fault;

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

pub(crate) fn entry(share: ResourceShare) -> Val {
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

fn entries(shares: Vec<ResourceShare>) -> Val {
    Val::List(shares.into_iter().map(entry).collect())
}

pub(crate) async fn authorization(
    capabilities: &Host,
    transaction: &mut PlatformTransaction,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    if let Some(write) = written(function, args)? {
        let shared = if transaction.is_open() {
            transaction.pend(write).await.map_err(fault)?
        } else {
            at_once(capabilities, invocation, write).await?
        };
        return Ok(match shared {
            Shared::Nothing => None,
            Shared::One(share) => Some(entry(share)),
            Shared::Many(shares) => Some(entries(shares)),
        });
    }
    let seen = transaction.seen();
    match function {
        "accessible" | "allowed" | "people" => listing(&seen, invocation, function, args).await,
        _ => asking(&seen, invocation, function, args).await,
    }
}

fn written(function: &str, args: &[Val]) -> Result<Option<Write>, Fault> {
    let owned = |value: &Val| text(value).map(str::to_owned);
    Ok(Some(match (function, args) {
        ("register", [kind, id]) => Write::Register {
            kind: owned(kind)?,
            id: owned(id)?,
        },
        ("register-shared", [kind, id, members]) => Write::RegisterShared {
            kind: owned(kind)?,
            id: owned(id)?,
            members: list(members)?
                .iter()
                .map(member)
                .collect::<Result<Vec<_>, Fault>>()?,
        },
        ("transfer", [kind, id, owner]) => Write::Transfer {
            kind: owned(kind)?,
            id: owned(id)?,
            owner: text(owner)?.parse().map_err(|_| malformed())?,
        },
        ("unregister", [kind, id]) => Write::Unregister {
            kind: owned(kind)?,
            id: owned(id)?,
        },
        ("grant", [kind, id, recipient, actions]) => Write::Share {
            kind: owned(kind)?,
            id: owned(id)?,
            grantee: grantee(recipient)?,
            actions: texts(actions)?,
        },
        ("grant-many", [kind, id, members]) => Write::ShareMany {
            kind: owned(kind)?,
            id: owned(id)?,
            members: list(members)?
                .iter()
                .map(member)
                .collect::<Result<Vec<_>, Fault>>()?,
        },
        ("revoke", [Val::S64(share)]) => Write::Revoke { share: *share },
        _ => return Ok(None),
    }))
}

async fn at_once(
    capabilities: &Host,
    invocation: &Invocation,
    write: Write,
) -> Result<Shared, Fault> {
    let ways = &capabilities.resources;
    let done = match write {
        Write::Register { kind, id } => ways.register(invocation, &kind, &id).await,
        Write::RegisterShared { kind, id, members } => {
            ways.register_shared(invocation, &kind, &id, &members).await
        }
        Write::Transfer { kind, id, owner } => ways.transfer(invocation, &kind, &id, owner).await,
        Write::Unregister { kind, id } => ways.unregister(invocation, &kind, &id).await,
        Write::Revoke { share } => ways.revoke_share(invocation, share).await,
        Write::Share {
            kind,
            id,
            grantee,
            actions,
        } => {
            let shared = ways.share(invocation, &kind, &id, grantee, &actions).await;
            return shared.map(Shared::One).map_err(fault);
        }
        Write::ShareMany { kind, id, members } => {
            let shared = ways.share_many(invocation, &kind, &id, &members).await;
            return shared.map(Shared::Many).map_err(fault);
        }
        Write::Guard { kind, id, guard } => {
            ways.guard_live_room(invocation, &kind, &id, &guard).await
        }
    };
    done.map(|()| Shared::Nothing).map_err(fault)
}

fn resource(target: &Val) -> Result<Resource, Fault> {
    Ok(Resource {
        owner: text(field(target, "owner")?)?.to_owned(),
        kind: text(field(target, "kind")?)?.to_owned(),
        id: text(field(target, "id")?)?.to_owned(),
    })
}

async fn asking(
    resources: &Resources,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("my-actions", [target]) => resources
            .my_actions(invocation, &resource(target)?)
            .await
            .map(|held| Some(strings(&held)))
            .map_err(fault),
        ("check", [target, action]) => {
            let resource = resource(target)?;
            let holds = resources
                .check(invocation, &resource, text(action)?)
                .await
                .map_err(fault)?;
            Ok(Some(Val::Bool(holds)))
        }
        ("grants", [kind, id]) => {
            let shares = resources
                .shares(invocation, text(kind)?, text(id)?)
                .await
                .map_err(fault)?;
            Ok(Some(entries(shares)))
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
    resources: &Resources,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("accessible", [kind, action, after, Val::U32(limit)]) => {
            let limit = usize::try_from(*limit).map_err(|_| malformed())?;
            let (kind, action) = (text(kind)?, text(action)?);
            let page = resources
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
            let page = resources.people_of(invocation, asked).await;
            Ok(Some(people_page(page.map_err(fault)?)))
        }
        ("allowed", [kind, id, action, people]) => {
            let (kind, id, action) = (text(kind)?, text(id)?, text(action)?);
            let people = resources
                .allowed(invocation, kind, id, action, &texts(people)?)
                .await
                .map_err(fault)?;
            Ok(Some(Val::List(people.into_iter().map(string).collect())))
        }
        _ => Err(malformed()),
    }
}
