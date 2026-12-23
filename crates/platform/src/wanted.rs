use acloud_core::capabilities::{CollectionDetails, Filter, Key, Operation, ShareGrantee};
use acloud_core::collections::{Kind, Role};
use acloud_runtime::{Fault, Val};

use crate::convert::{field, list, malformed, optional_text, text};

fn named(value: &Val) -> Result<&str, Fault> {
    match value {
        Val::Enum(name) => Ok(name),
        _ => Err(malformed()),
    }
}

pub(crate) fn kind(value: &Val) -> Result<Kind, Fault> {
    match named(value)? {
        "calendar" => Ok(Kind::Calendar),
        "address-book" => Ok(Kind::AddressBook),
        _ => Err(malformed()),
    }
}

pub(crate) fn role(value: &Val) -> Result<Role, Fault> {
    match named(value)? {
        "owner" => Ok(Role::Owner),
        other => Role::parse(other).ok_or_else(malformed),
    }
}

pub(crate) fn details(value: &Val) -> Result<CollectionDetails, Fault> {
    let one = |name| field(value, name).and_then(text).map(str::to_owned);
    Ok(CollectionDetails {
        name: one("name")?,
        description: one("description")?,
        color: one("color")?,
        timezone: one("timezone")?,
    })
}

pub(crate) fn filter(value: &Val) -> Result<Filter, Fault> {
    let one = |name| {
        field(value, name)
            .and_then(optional_text)
            .map(|found| found.map(str::to_owned))
    };
    Ok(Filter {
        text: one("text")?,
        category: one("category")?,
    })
}

pub(crate) fn key(value: &Val) -> Result<Key, Fault> {
    Ok(Key {
        collection: text(field(value, "collection")?)?.to_owned(),
        uid: text(field(value, "uid")?)?.to_owned(),
    })
}

pub(crate) fn keys(value: &Val) -> Result<Vec<Key>, Fault> {
    list(value)?.iter().map(key).collect()
}

pub(crate) fn grantee(value: &Val) -> Result<ShareGrantee, Fault> {
    let Val::Variant(case, Some(id)) = value else {
        return Err(malformed());
    };
    let id = text(id)?.parse().map_err(|_| malformed())?;
    match case.as_str() {
        "user" => Ok(ShareGrantee::User(id)),
        "group" => Ok(ShareGrantee::Group(id)),
        _ => Err(malformed()),
    }
}

fn operation(value: &Val) -> Result<Operation, Fault> {
    let Val::Variant(case, Some(body)) = value else {
        return Err(malformed());
    };
    let key = key(field(body, "key")?)?;
    let one = |name| field(body, name).and_then(text).map(str::to_owned);
    match case.as_str() {
        "put" => Ok(Operation::Put {
            key,
            data: one("data")?,
            etag: optional_text(field(body, "etag")?)?.map(str::to_owned),
        }),
        "remove" => Ok(Operation::Remove {
            key,
            etag: one("etag")?,
        }),
        "move" => Ok(Operation::Move {
            key,
            etag: one("etag")?,
            target: one("target")?,
        }),
        _ => Err(malformed()),
    }
}

pub(crate) fn operations(value: &Val) -> Result<Vec<Operation>, Fault> {
    list(value)?.iter().map(operation).collect()
}
