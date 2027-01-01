use crate::acloud::platform::authorization;
use crate::{failed, holders};

pub(crate) fn shown_share(share: &authorization::ShareEntry) -> String {
    let to = match &share.grantee {
        authorization::Grantee::User(id) => format!("user {id}"),
        authorization::Grantee::Group(id) => format!("group {id}"),
        authorization::Grantee::Everyone => "everyone".to_owned(),
    };
    format!("{}|{to}|{}", share.id, share.actions.join(","))
}

pub(crate) fn grantee(to: &str) -> authorization::Grantee {
    if to == "everyone" {
        return authorization::Grantee::Everyone;
    }
    match to.strip_prefix("group:") {
        Some(group) => authorization::Grantee::Group(group.to_owned()),
        None => authorization::Grantee::User(to.to_owned()),
    }
}

fn names(actions: &str) -> Vec<String> {
    actions.split(',').map(str::to_owned).collect()
}

fn members_of(members: &[&str]) -> Vec<authorization::Member> {
    members
        .iter()
        .filter_map(|member| member.split_once('='))
        .map(|(to, actions)| authorization::Member {
            grantee: grantee(to),
            actions: names(actions),
        })
        .collect()
}

fn register_shared(kind: &str, id: &str, members: &[&str]) -> Result<String, String> {
    authorization::register_shared(kind, id, &members_of(members))
        .map(|()| String::new())
        .map_err(errors!(authorization))
}

fn grant_many(kind: &str, id: &str, members: &[&str]) -> Result<String, String> {
    authorization::grant_many(kind, id, &members_of(members))
        .map(|shares| shares.len().to_string())
        .map_err(errors!(authorization))
}

fn grant(kind: &str, id: &str, to: &str, actions: &str) -> Result<String, String> {
    authorization::grant(kind, id, &grantee(to), &names(actions))
        .map(|share| share.id.to_string())
        .map_err(errors!(authorization))
}

pub(crate) fn sharing(step: &[&str]) -> Option<Result<String, String>> {
    Some(match step {
        ["check", owner, kind, id, action] => {
            let target = authorization::ResourceRef {
                owner: (*owner).to_owned(),
                kind: (*kind).to_owned(),
                id: (*id).to_owned(),
            };
            authorization::check(&target, action)
                .map(|held| held.to_string())
                .map_err(errors!(authorization))
        }
        ["register", kind, id] => authorization::register(kind, id)
            .map(|()| String::new())
            .map_err(errors!(authorization)),
        ["transfer", kind, id, user] => authorization::transfer(kind, id, user)
            .map(|()| String::new())
            .map_err(errors!(authorization)),
        ["unregister", kind, id] => authorization::unregister(kind, id)
            .map(|()| String::new())
            .map_err(errors!(authorization)),
        ["grant", kind, id, to, actions] => grant(kind, id, to, actions),
        ["shared", kind, id, members @ ..] => register_shared(kind, id, members),
        ["grant-many", kind, id, members @ ..] => grant_many(kind, id, members),
        ["grants", kind, id] => authorization::grants(kind, id)
            .map(|shares| shares.iter().map(shown_share).collect::<Vec<_>>().join(";"))
            .map_err(errors!(authorization)),
        ["revoke", share] => authorization::revoke(share.parse().unwrap_or_default())
            .map(|()| String::new())
            .map_err(errors!(authorization)),
        _ => return None,
    })
}

fn accessible(kind: &str, action: &str, after: &str, limit: &str) -> Result<String, String> {
    let after = Some(after).filter(|after| !after.is_empty());
    let page = authorization::accessible(kind, action, after, limit.parse().unwrap_or_default())
        .map_err(errors!(authorization))?;
    let resources: Vec<String> = page
        .resources
        .iter()
        .map(|found| format!("{}={}", found.id, found.actions.join(",")))
        .collect();
    Ok(format!(
        "{}|{}",
        resources.join(";"),
        page.next.unwrap_or_default()
    ))
}

pub(crate) fn listing(step: &[&str]) -> Option<Result<String, String>> {
    Some(match step {
        ["accessible", kind, action, after, limit] => accessible(kind, action, after, limit),
        ["people", kind, id, action, after, limit] => holders::of(kind, id, action, after, limit),
        ["allowed", kind, id, action, people @ ..] => {
            let people: Vec<String> = people.iter().map(|id| (*id).to_owned()).collect();
            authorization::allowed(kind, id, action, &people)
                .map(|found| found.join(","))
                .map_err(errors!(authorization))
        }
        _ => return None,
    })
}
