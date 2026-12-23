use acloud_core::capabilities::{
    Alarm, Applied, CollectionChanges, CollectionShare, CollectionView, EntryPage, Fetched, Key,
    Occurring, Page, ShareGrantee, Span, StoredObject, Written,
};
use acloud_core::collections::Kind;
use acloud_runtime::Val;

use crate::convert::{case, optional, record, string, strings};

pub(crate) fn listed<T>(found: Vec<T>, each: impl Fn(T) -> Val) -> Val {
    Val::List(found.into_iter().map(each).collect())
}

fn kind(kind: Kind) -> Val {
    Val::Enum(
        match kind {
            Kind::Calendar => "calendar",
            Kind::AddressBook => "address-book",
        }
        .to_owned(),
    )
}

pub(crate) fn collection(found: CollectionView) -> Val {
    record(vec![
        ("id", string(found.id)),
        ("kind", kind(found.kind)),
        ("name", string(found.name)),
        ("description", string(found.description)),
        ("color", string(found.color)),
        ("timezone", string(found.timezone)),
        ("components", strings(&found.components)),
        ("role", Val::Enum(found.role.as_str().to_owned())),
        ("owner", string(found.owner)),
        ("owner-name", string(found.owner_name)),
        ("is-default", Val::Bool(found.is_default)),
        ("token", string(found.token)),
    ])
}

fn key(found: Key) -> Val {
    record(vec![
        ("collection", string(found.collection)),
        ("uid", string(found.uid)),
    ])
}

fn object(found: StoredObject) -> Val {
    record(vec![
        ("key", key(found.key)),
        ("etag", string(found.etag)),
        ("component", string(found.component)),
        ("data", string(found.data)),
        ("masked", Val::Bool(found.masked)),
    ])
}

fn next(found: Option<String>) -> Val {
    optional(found.map(string))
}

pub(crate) fn page(found: Page) -> Val {
    record(vec![
        ("items", listed(found.items, object)),
        ("next", next(found.next)),
    ])
}

pub(crate) fn fetched(found: Fetched) -> Val {
    record(vec![
        ("items", listed(found.items, object)),
        ("rest", listed(found.rest, key)),
    ])
}

pub(crate) fn entry_page(found: EntryPage) -> Val {
    let items = listed(found.items, |entry| {
        record(vec![
            ("key", key(entry.key)),
            ("etag", string(entry.etag)),
            ("title", string(entry.title)),
        ])
    });
    record(vec![
        ("items", items),
        ("total", Val::U32(found.total)),
        ("next", next(found.next)),
    ])
}

pub(crate) fn category((name, count): (String, u32)) -> Val {
    record(vec![("name", string(name)), ("count", Val::U32(count))])
}

fn occurrence(found: Occurring) -> Val {
    record(vec![
        ("key", key(found.key)),
        ("start", Val::S64(found.start)),
        ("end", Val::S64(found.end)),
    ])
}

pub(crate) fn span(found: Span) -> Val {
    record(vec![
        ("objects", listed(found.objects, object)),
        ("occurrences", listed(found.occurrences, occurrence)),
        ("truncated", listed(found.truncated, key)),
        ("next", next(found.next)),
    ])
}

pub(crate) fn changes(found: CollectionChanges) -> Val {
    record(vec![
        ("changed", listed(found.changed, object)),
        ("removed", strings(&found.removed)),
        ("token", string(found.token)),
        ("more", Val::Bool(found.more)),
    ])
}

fn written(found: Written) -> Val {
    record(vec![("key", key(found.key)), ("etag", next(found.etag))])
}

pub(crate) fn applied(found: Applied) -> Val {
    record(vec![
        ("items", listed(found.items, written)),
        ("not-notified", strings(&found.not_notified)),
    ])
}

pub(crate) fn share(found: CollectionShare) -> Val {
    let grantee = match found.grantee {
        ShareGrantee::User(id) => case("user", string(id.to_string())),
        ShareGrantee::Group(id) => case("group", string(id.to_string())),
    };
    record(vec![
        ("id", string(found.id)),
        ("grantee", grantee),
        ("name", string(found.name)),
        ("role", Val::Enum(found.role.as_str().to_owned())),
    ])
}

pub(crate) fn invitation(found: acloud_core::capabilities::Waiting) -> Val {
    record(vec![
        ("key", key(found.key)),
        ("title", string(found.title)),
        ("start", Val::S64(found.start)),
        ("organizer", string(found.organizer)),
    ])
}

pub fn alarm_value(alarm: &Alarm) -> Val {
    let key = record(vec![
        ("collection", string(&alarm.collection)),
        ("uid", string(&alarm.uid)),
    ]);
    let about = record(vec![
        ("kind", string("calendar")),
        ("id", string(&alarm.collection)),
    ]);
    record(vec![
        ("id", string(&alarm.id)),
        ("person", string(&alarm.person)),
        ("key", key),
        ("title", string(&alarm.title)),
        ("start", Val::S64(alarm.start)),
        ("about", about),
    ])
}
