use acloud_core::capabilities::{
    MailAddressee, MailChanges, MailDisplay, MailHeader, MailMailbox, MailMessage, MailPart,
    MailThread, ThreadChange,
};
use acloud_runtime::Val;

use crate::convert::{listed, optional, record, string, strings};

fn count(value: i64) -> Val {
    Val::U64(u64::try_from(value).unwrap_or_default())
}

fn identifier(value: i64) -> Val {
    string(value.to_string())
}

pub(super) fn address(found: MailAddressee) -> Val {
    record(vec![
        ("name", string(found.name)),
        ("address", string(found.address)),
    ])
}

pub(super) fn mailbox(found: MailMailbox) -> Val {
    record(vec![
        ("id", string(found.id)),
        ("name", string(found.name)),
        ("purpose", Val::Enum(found.purpose)),
        ("total", Val::U64(found.total)),
        ("unread", Val::U64(found.unread)),
    ])
}

pub(super) fn thread(found: MailThread) -> Val {
    record(vec![
        ("id", identifier(found.id)),
        ("mailbox", identifier(found.mailbox)),
        ("message", identifier(found.message)),
        ("subject", string(found.subject)),
        ("sender", string(found.sender)),
        ("sender-address", string(found.sender_address)),
        ("recipients", string(found.recipients)),
        ("preview", string(found.preview)),
        ("labels", strings(&found.labels)),
        ("messages", count(found.messages)),
        ("unread", count(found.unread)),
        ("is-starred", Val::Bool(found.is_starred)),
        ("has-attachments", Val::Bool(found.has_attachments)),
        ("is-draft", Val::Bool(found.is_draft)),
        ("at", count(found.at)),
    ])
}

pub(super) fn header(found: MailHeader) -> Val {
    record(vec![
        ("id", identifier(found.id)),
        ("thread", identifier(found.thread)),
        ("mailboxes", listed(found.mailboxes, identifier)),
        ("subject", string(found.subject)),
        ("sender", string(found.sender)),
        ("sender-address", string(found.sender_address)),
        ("recipients", string(found.recipients)),
        ("copies", string(found.copies)),
        ("labels", strings(&found.labels)),
        ("is-read", Val::Bool(found.is_read)),
        ("is-starred", Val::Bool(found.is_starred)),
        ("is-draft", Val::Bool(found.is_draft)),
        ("is-answered", Val::Bool(found.is_answered)),
        ("preview", string(found.preview)),
        ("has-attachments", Val::Bool(found.has_attachments)),
        ("size", count(found.size)),
        ("at", count(found.at)),
    ])
}

fn part(found: MailPart) -> Val {
    record(vec![
        ("index", Val::U32(found.index)),
        ("name", string(found.name)),
        ("media-type", string(found.media_type)),
        ("size", Val::U64(found.size)),
        ("content-id", optional(found.content_id.map(string))),
        ("is-inline", Val::Bool(found.is_inline)),
    ])
}

pub(super) fn message(found: MailMessage) -> Val {
    record(vec![
        ("header", header(found.header)),
        ("message-id", optional(found.message_id.map(string))),
        ("author", optional(found.from.map(address))),
        ("reply-to", listed(found.reply_to, address)),
        ("recipients", listed(found.to, address)),
        ("copies", listed(found.cc, address)),
        ("blind-copies", listed(found.bcc, address)),
        ("text", string(found.text)),
        ("parts", listed(found.parts, part)),
        ("is-truncated", Val::Bool(found.is_truncated)),
    ])
}

pub(super) fn display(found: MailDisplay) -> Val {
    record(vec![
        ("message", string(found.message)),
        ("blocks", string(found.blocks)),
        (
            "remote-pictures",
            Val::U32(u32::try_from(found.remote.len()).unwrap_or(u32::MAX)),
        ),
        ("is-cut", Val::Bool(found.is_cut)),
    ])
}

fn change(found: ThreadChange) -> Val {
    record(vec![
        ("thread", identifier(found.thread)),
        ("mailbox", identifier(found.mailbox)),
        ("gone", Val::Bool(found.gone)),
    ])
}

pub(super) fn changes(found: MailChanges) -> Val {
    record(vec![
        ("token", string(found.token)),
        ("threads", listed(found.threads, change)),
        ("mailboxes", Val::Bool(found.mailboxes)),
        ("more", Val::Bool(found.more)),
    ])
}
