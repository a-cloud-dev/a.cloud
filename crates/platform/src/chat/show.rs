use acloud_core::capabilities::{
    ChatChanges, ChatDetails, ChatEvent, ChatMember, ChatReaction, ChatRoom, ChatTimeline,
};
use acloud_runtime::Val;

use crate::convert::{listed, optional, record, string};

fn maybe(value: Option<String>) -> Val {
    optional(value.map(string))
}

fn reaction(found: ChatReaction) -> Val {
    record(vec![
        ("key", string(found.key)),
        ("count", Val::U32(found.count)),
        ("people", listed(found.people, string)),
        ("mine", maybe(found.own)),
    ])
}

pub(super) fn event(found: ChatEvent) -> Val {
    record(vec![
        ("id", string(found.id)),
        ("room", string(found.room)),
        ("cursor", Val::U64(found.cursor)),
        ("sender", string(found.sender)),
        ("person", maybe(found.person)),
        ("sender-name", string(found.sender_name)),
        ("kind", string(found.kind)),
        ("state-key", maybe(found.state_key)),
        ("content", maybe(found.content)),
        ("is-edited", Val::Bool(found.is_edited)),
        ("is-redacted", Val::Bool(found.is_redacted)),
        ("is-encrypted", Val::Bool(found.is_encrypted)),
        ("at", Val::U64(found.at)),
        ("transaction", maybe(found.transaction)),
        ("thread", maybe(found.thread)),
        ("reply-to", maybe(found.reply_to)),
        ("replies", Val::U32(found.replies)),
        ("reactions", listed(found.reactions, reaction)),
    ])
}

pub(super) fn room(found: ChatRoom) -> Val {
    record(vec![
        ("id", string(found.id)),
        ("name", string(found.name)),
        ("topic", string(found.topic)),
        ("kind", string(found.kind)),
        ("avatar", maybe(found.avatar)),
        ("is-encrypted", Val::Bool(found.is_encrypted)),
        ("is-invite", Val::Bool(found.is_invite)),
        ("unread", Val::U32(found.unread)),
        ("mentions", Val::U32(found.mentions)),
        ("latest", optional(found.latest.map(event))),
    ])
}

fn member(found: ChatMember) -> Val {
    record(vec![
        ("person", maybe(found.person)),
        ("address", string(found.address)),
        ("name", string(found.name)),
        ("membership", string(found.membership)),
        ("power", Val::S64(found.power)),
    ])
}

fn receipt((person, event, at): (String, String, u64)) -> Val {
    record(vec![
        ("person", string(person)),
        ("event", string(event)),
        ("at", Val::U64(at)),
    ])
}

pub(super) fn details(found: ChatDetails) -> Val {
    record(vec![
        ("summary", room(found.room)),
        ("members", listed(found.members, member)),
        ("can-send", Val::Bool(found.can_send)),
        ("can-invite", Val::Bool(found.can_invite)),
        ("can-manage", Val::Bool(found.can_manage)),
        ("notify", string(found.notify)),
        ("receipts", listed(found.receipts, receipt)),
        ("typing", listed(found.typing, string)),
    ])
}

pub(super) fn timeline(found: ChatTimeline) -> Val {
    record(vec![
        ("events", listed(found.events, event)),
        ("previous", maybe(found.previous)),
        ("next", maybe(found.next)),
    ])
}

pub(super) fn changes(found: ChatChanges) -> Val {
    record(vec![
        ("rooms", listed(found.rooms, string)),
        ("token", string(found.token)),
        ("is-reset", Val::Bool(found.is_reset)),
    ])
}
