use crate::acloud::platform::{collections, scheduling};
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

fn kind(text: &str) -> collections::Kind {
    match text {
        "address-book" => collections::Kind::AddressBook,
        _ => collections::Kind::Calendar,
    }
}

fn role(text: &str) -> collections::Role {
    match text {
        "busy" => collections::Role::Busy,
        "edit" => collections::Role::Edit,
        "manage" => collections::Role::Manage,
        "owner" => collections::Role::Owner,
        _ => collections::Role::View,
    }
}

fn role_name(role: collections::Role) -> &'static str {
    match role {
        collections::Role::Busy => "busy",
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

fn summary(data: &str) -> &str {
    data.lines()
        .find_map(|line| {
            line.strip_prefix("SUMMARY:")
                .or_else(|| line.strip_prefix("FN:"))
        })
        .unwrap_or_default()
}

fn objects(found: &[collections::Object]) -> String {
    let shown = found.iter().map(|object| {
        let seen = if object.masked { "masked" } else { "full" };
        format!("{}|{seen}|{}", object.key.uid, summary(&object.data))
    });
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

fn applied(done: collections::Applied) -> String {
    let shown = done.items.iter().map(|written| {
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
        timezone: "Europe/Berlin".to_owned(),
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
        ["add-quietly", id, all @ ..] => collections::apply_quietly(&additions(id, all))
            .map(applied)
            .map_err(errors!(collections)),
        _ => return None,
    })
}

fn managing(step: &[&str]) -> Option<Result<String, String>> {
    let done = |()| String::new();
    Some(match step {
        ["cols", of] => collections::all(kind(of))
            .map(|found| found.iter().map(collection).collect::<Vec<_>>().join(","))
            .map_err(errors!(collections)),
        ["mkcol", of, name] => collections::create(kind(of), &details(name))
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
        ["between", in_ids, start, end] => {
            let (start, end) = (
                start.parse().unwrap_or_default(),
                end.parse().unwrap_or_default(),
            );
            collections::between(&ids(in_ids), start, end, None)
                .map(|span| {
                    let times: Vec<String> = span
                        .occurrences
                        .iter()
                        .map(|one| format!("{}@{}", one.key.uid, one.start))
                        .collect();
                    format!("{};{}", objects(&span.objects), times.join(","))
                })
                .map_err(errors!(collections))
        }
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

fn planning(step: &[&str]) -> Option<Result<String, String>> {
    Some(match step {
        ["respond", id, uid, answer] => {
            let response = match *answer {
                "accepted" => scheduling::Response::Accepted,
                "declined" => scheduling::Response::Declined,
                _ => scheduling::Response::Tentative,
            };
            scheduling::respond(&key(id, uid), response)
                .map(applied)
                .map_err(errors!(scheduling))
        }
        ["invitations"] => scheduling::invitations(10)
            .map(|found| {
                let shown = found
                    .iter()
                    .map(|one| format!("{}|{}|{}", shown_key(&one.key), one.title, one.organizer));
                shown.collect::<Vec<_>>().join(",")
            })
            .map_err(errors!(scheduling)),
        ["addresses", people] => scheduling::addresses(&ids(people))
            .map(|found| found.join(","))
            .map_err(errors!(scheduling)),
        ["my-addresses"] => scheduling::my_addresses()
            .map(|found| found.join(","))
            .map_err(errors!(scheduling)),
        ["busy", person, start, end] => {
            let (start, end) = (
                start.parse().unwrap_or_default(),
                end.parse().unwrap_or_default(),
            );
            scheduling::free_busy(&ids(person), start, end)
                .map(|found| {
                    let shown = found.iter().map(|one| {
                        let spans: Vec<String> = one
                            .spans
                            .iter()
                            .map(|span| format!("{}-{}", span.start, span.end))
                            .collect();
                        format!("{}|{}|{}", one.name, one.visible, spans.join("+"))
                    });
                    shown.collect::<Vec<_>>().join(",")
                })
                .map_err(errors!(scheduling))
        }
        _ => return None,
    })
}

pub(crate) fn synced(step: &[&str]) -> Option<Result<String, String>> {
    writing(step)
        .or_else(|| managing(step))
        .or_else(|| entries(step))
        .or_else(|| reading(step))
        .or_else(|| planning(step))
}
