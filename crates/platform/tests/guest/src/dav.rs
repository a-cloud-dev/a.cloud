use crate::acloud::platform::collections;
use crate::failed;

fn optional(text: &str) -> Option<String> {
    (text != "-").then(|| text.to_owned())
}

fn ids(text: &str) -> Vec<String> {
    text.split(',').map(str::to_owned).collect()
}

fn key(collection: &str, uid: &str) -> collections::ObjectKey {
    collections::ObjectKey {
        collection: collection.to_owned(),
        uid: uid.to_owned(),
    }
}

fn role(text: &str) -> collections::Role {
    match text {
        "edit" => collections::Role::Edit,
        "manage" => collections::Role::Manage,
        "owner" => collections::Role::Owner,
        _ => collections::Role::View,
    }
}

fn role_name(role: collections::Role) -> &'static str {
    match role {
        collections::Role::View => "view",
        collections::Role::Edit => "edit",
        collections::Role::Manage => "manage",
        collections::Role::Owner => "owner",
    }
}

fn line(data: &str, name: &str) -> String {
    let whole = data.replace("\r\n ", "");
    let mut lines = whole.lines();
    lines
        .find(|line| line.starts_with(name))
        .unwrap_or_default()
        .to_owned()
}

fn shown_key(key: &collections::ObjectKey) -> String {
    format!("{}/{}", key.collection, key.uid)
}

fn full_name(data: &str) -> &str {
    data.lines()
        .find_map(|line| line.strip_prefix("FN:"))
        .unwrap_or_default()
}

fn objects(found: &[collections::Object]) -> String {
    let shown = found
        .iter()
        .map(|object| format!("{}|{}", object.key.uid, full_name(&object.data)));
    shown.collect::<Vec<_>>().join(",")
}

fn collection(found: &collections::Collection) -> String {
    format!(
        "{}|{}|{}|{}|{}",
        found.id,
        found.name,
        role_name(found.role),
        found.is_default,
        found.owner_name
    )
}

fn applied(done: Vec<collections::Written>) -> String {
    let shown = done.iter().map(|written| {
        let etag = written.etag.as_deref().unwrap_or("-");
        format!("{}={etag}", shown_key(&written.key))
    });
    shown.collect::<Vec<_>>().join(",")
}

fn apply(operation: collections::Operation) -> Result<String, String> {
    collections::apply(&[operation])
        .map(applied)
        .map_err(errors!(collections))
}

fn details(name: &str) -> collections::Details {
    collections::Details {
        name: name.to_owned(),
        description: String::new(),
        color: "#336699".to_owned(),
    }
}

fn additions(id: &str, all: &[&str]) -> Vec<collections::Operation> {
    let put = |data: &&str| collections::Put {
        key: key(id, line(data, "UID:").trim_start_matches("UID:")),
        data: (*data).to_owned(),
        etag: None,
    };
    all.iter()
        .map(put)
        .map(collections::Operation::Put)
        .collect()
}

fn writing(step: &[&str]) -> Option<Result<String, String>> {
    Some(match step {
        ["put", id, uid, data, etag] => apply(collections::Operation::Put(collections::Put {
            key: key(id, uid),
            data: (*data).to_owned(),
            etag: optional(etag),
        })),
        ["remove", id, uid, etag] => apply(collections::Operation::Remove(collections::Removal {
            key: key(id, uid),
            etag: (*etag).to_owned(),
        })),
        ["move", id, uid, etag, target] => apply(collections::Operation::Move(collections::Move {
            key: key(id, uid),
            etag: (*etag).to_owned(),
            target: (*target).to_owned(),
        })),
        ["add-all", id, all @ ..] => collections::apply(&additions(id, all))
            .map(applied)
            .map_err(errors!(collections)),
        _ => return None,
    })
}

fn managing(step: &[&str]) -> Option<Result<String, String>> {
    let done = |()| String::new();
    Some(match step {
        ["cols"] => collections::all()
            .map(|found| found.iter().map(collection).collect::<Vec<_>>().join(","))
            .map_err(errors!(collections)),
        ["mkcol", name] => collections::create(&details(name))
            .map(|made| made.id)
            .map_err(errors!(collections)),
        ["rename", id, name] => collections::update(id, &details(name))
            .map(|made| made.name)
            .map_err(errors!(collections)),
        ["rmcol", id] => collections::delete(id)
            .map(done)
            .map_err(errors!(collections)),
        ["grant", id, who, as_role] => {
            let grantee = match who.strip_prefix("group:") {
                Some(group) => collections::Grantee::Group(group.to_owned()),
                None => collections::Grantee::User((*who).to_owned()),
            };
            collections::grant(id, &grantee, role(as_role))
                .map(|share| share.id)
                .map_err(errors!(collections))
        }
        ["shares", id] => collections::shares(id)
            .map(|found| {
                let shown = found
                    .iter()
                    .map(|share| format!("{}|{}", share.name, role_name(share.role)));
                shown.collect::<Vec<_>>().join(",")
            })
            .map_err(errors!(collections)),
        ["revoke", id, share] => collections::revoke(id, share)
            .map(done)
            .map_err(errors!(collections)),
        ["leave", id] => collections::leave(id)
            .map(done)
            .map_err(errors!(collections)),
        _ => return None,
    })
}

fn entries(step: &[&str]) -> Option<Result<String, String>> {
    let ["entries", in_ids, text, category, after, limit] = step else {
        return None;
    };
    let filter = collections::Filter {
        text: optional(text),
        category: optional(category),
    };
    let limit = limit.parse().unwrap_or_default();
    let found = collections::entries(&ids(in_ids), &filter, optional(after).as_deref(), limit);
    Some(
        found
            .map(|page| {
                let titles: Vec<&str> = page.items.iter().map(|one| one.title.as_str()).collect();
                let next = page.next.unwrap_or_else(|| "-".to_owned());
                format!("{};{};{next}", page.total, titles.join(","))
            })
            .map_err(errors!(collections)),
    )
}

fn reading(step: &[&str]) -> Option<Result<String, String>> {
    Some(match step {
        ["cats", in_ids] => collections::categories(&ids(in_ids))
            .map(|found| {
                let shown = found
                    .iter()
                    .map(|one| format!("{}={}", one.name, one.count));
                shown.collect::<Vec<_>>().join(",")
            })
            .map_err(errors!(collections)),
        ["objects", id, after, limit] => {
            let limit = limit.parse().unwrap_or_default();
            collections::objects(id, optional(after).as_deref(), limit)
                .map(|page| {
                    let next = page.next.unwrap_or_else(|| "-".to_owned());
                    format!("{};{next}", objects(&page.items))
                })
                .map_err(errors!(collections))
        }
        ["get", id, uid] => collections::get(&[key(id, uid)])
            .map(|found| objects(&found.items))
            .map_err(errors!(collections)),
        ["line", id, uid, name] => collections::get(&[key(id, uid)])
            .map(|found| {
                found
                    .items
                    .first()
                    .map_or_else(String::new, |object| line(&object.data, name))
            })
            .map_err(errors!(collections)),
        ["sync", id, since, limit] => {
            let limit = limit.parse().unwrap_or_default();
            collections::changes(id, optional(since).as_deref(), limit)
                .map(|delta| {
                    format!(
                        "{};{};{};{}",
                        objects(&delta.changed),
                        delta.removed.join(","),
                        delta.token,
                        delta.more
                    )
                })
                .map_err(errors!(collections))
        }
        _ => return None,
    })
}

pub(crate) fn synced(step: &[&str]) -> Option<Result<String, String>> {
    writing(step)
        .or_else(|| managing(step))
        .or_else(|| entries(step))
        .or_else(|| reading(step))
}
