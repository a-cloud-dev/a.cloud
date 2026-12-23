use acloud_core::capabilities::{
    CallBlobs, Capabilities, ChatContent, ChatMembershipChange, ChatMessage, ChatNotify,
    ChatSettings, Invocation,
};
use acloud_runtime::{Fault, Val};

use crate::convert::{
    boolean, field, listed, malformed, optional_text, records, string, text, texts,
};
use crate::fault;

fn owned(value: &Val) -> Result<Option<String>, Fault> {
    Ok(optional_text(value)?.map(str::to_owned))
}

fn content(value: &Val) -> Result<ChatContent, Fault> {
    let Val::Variant(name, Some(given)) = value else {
        return Err(malformed());
    };
    match name.as_str() {
        "text" => Ok(ChatContent::Text(text(given)?.to_owned())),
        "emote" => Ok(ChatContent::Emote(text(given)?.to_owned())),
        "file" => Ok(ChatContent::File {
            blob: text(field(given, "blob")?)?.to_owned(),
            caption: text(field(given, "caption")?)?.to_owned(),
        }),
        _ => Err(malformed()),
    }
}

fn message(value: &Val) -> Result<ChatMessage, Fault> {
    Ok(ChatMessage {
        room: text(field(value, "room")?)?.to_owned(),
        content: content(field(value, "content")?)?,
        thread: owned(field(value, "thread")?)?,
        reply_to: owned(field(value, "reply-to")?)?,
        mentions: texts(field(value, "mentions")?)?,
        key: text(field(value, "key")?)?.to_owned(),
    })
}

fn mark(value: &Val) -> Result<(String, String), Fault> {
    Ok((
        text(field(value, "room")?)?.to_owned(),
        text(field(value, "event")?)?.to_owned(),
    ))
}

fn chosen(value: &Val) -> Result<&str, Fault> {
    match value {
        Val::Enum(name) => Ok(name),
        _ => Err(malformed()),
    }
}

fn change(value: &Val) -> Result<ChatMembershipChange, Fault> {
    match chosen(value)? {
        "invite" => Ok(ChatMembershipChange::Invite),
        "remove" => Ok(ChatMembershipChange::Remove),
        "ban" => Ok(ChatMembershipChange::Ban),
        "unban" => Ok(ChatMembershipChange::Unban),
        _ => Err(malformed()),
    }
}

fn level(value: &Val) -> Result<i64, Fault> {
    match chosen(value)? {
        "member" => Ok(0),
        "moderator" => Ok(50),
        "admin" => Ok(100),
        _ => Err(malformed()),
    }
}

fn notify(value: &Val) -> Result<ChatNotify, Fault> {
    match chosen(value)? {
        "everything" => Ok(ChatNotify::Everything),
        "mentions" => Ok(ChatNotify::Mentions),
        "nothing" => Ok(ChatNotify::Nothing),
        _ => Err(malformed()),
    }
}

pub(super) async fn messages(
    capabilities: &Capabilities,
    invocation: &Invocation,
    call: &CallBlobs,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let answered = match (function, args) {
        ("create", [wanted]) => capabilities
            .chat_create(
                invocation,
                text(field(wanted, "name")?)?,
                &texts(field(wanted, "people")?)?,
                boolean(field(wanted, "is-direct")?)?,
                text(field(wanted, "key")?)?,
            )
            .await
            .map(|room| Some(string(room))),
        ("send", [messages]) => capabilities
            .chat_send(invocation, &records(messages, message)?, call)
            .await
            .map(|sent| Some(listed(sent, string))),
        ("edit", [room, event, words, key]) => capabilities
            .chat_edit(
                invocation,
                text(room)?,
                text(event)?,
                text(words)?,
                text(key)?,
            )
            .await
            .map(|sent| Some(string(sent))),
        ("react", [room, event, reaction, key]) => capabilities
            .chat_react(
                invocation,
                text(room)?,
                text(event)?,
                text(reaction)?,
                text(key)?,
            )
            .await
            .map(|sent| Some(string(sent))),
        ("redact", [room, event, key]) => capabilities
            .chat_redact(invocation, text(room)?, text(event)?, text(key)?)
            .await
            .map(|()| None),
        _ => return Err(malformed()),
    };
    answered.map_err(fault)
}

pub(super) async fn room(
    capabilities: &Capabilities,
    invocation: &Invocation,
    call: &CallBlobs,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let answered = match (function, args) {
        ("mark-read", [marks]) => {
            capabilities
                .chat_mark_read(invocation, &records(marks, mark)?)
                .await
        }
        ("set-typing", [room, typing]) => {
            capabilities
                .chat_set_typing(invocation, text(room)?, boolean(typing)?)
                .await
        }
        ("join", [room]) => capabilities.chat_join(invocation, text(room)?).await,
        ("leave", [room]) => capabilities.chat_leave(invocation, text(room)?).await,
        ("change-membership", [room, person, wanted]) => {
            let wanted = change(wanted)?;
            capabilities
                .chat_change_membership(invocation, text(room)?, text(person)?, wanted)
                .await
        }
        ("set-role", [room, person, role]) => {
            capabilities
                .chat_set_role(invocation, text(room)?, text(person)?, level(role)?)
                .await
        }
        ("set-room", [room, changes]) => {
            let settings = ChatSettings {
                name: owned(field(changes, "name")?)?,
                topic: owned(field(changes, "topic")?)?,
                avatar: owned(field(changes, "avatar")?)?,
            };
            capabilities
                .chat_set_room(invocation, text(room)?, &settings, call)
                .await
        }
        ("set-notify", [room, wanted]) => {
            capabilities
                .chat_set_notify(invocation, text(room)?, notify(wanted)?)
                .await
        }
        _ => return Err(malformed()),
    };
    answered.map(|()| None).map_err(fault)
}
