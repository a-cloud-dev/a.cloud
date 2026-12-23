use crate::acloud::platform::{calls, chat, types};
use crate::failed;

fn shown(event: &chat::Event) -> String {
    let reactions: Vec<String> = event
        .reactions
        .iter()
        .map(|found| format!("{}{}", found.key, found.count))
        .collect();
    format!(
        "{}|{}|{}|{}|{}",
        event.sender_name,
        event.content.clone().unwrap_or_default(),
        event.is_edited,
        event.replies,
        reactions.join("+")
    )
}

fn lines(events: &[chat::Event]) -> String {
    events.iter().map(shown).collect::<Vec<_>>().join("~")
}

fn optional(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_owned())
}

fn rooms() -> Result<String, String> {
    let page = chat::rooms(None, 50).map_err(errors!(types))?;
    let shown: Vec<String> = page
        .items
        .iter()
        .map(|room| {
            let latest = room.latest.as_ref().map(|event| event.id.clone());
            format!(
                "{}:{}:{}:{}",
                room.id,
                room.name,
                room.unread,
                latest.unwrap_or_default()
            )
        })
        .collect();
    Ok(shown.join(","))
}

fn open(room: &str) -> Result<String, String> {
    let details = chat::open(room).map_err(errors!(types))?;
    let members: Vec<String> = details
        .members
        .iter()
        .map(|member| format!("{}={}", member.name, member.power))
        .collect();
    Ok(format!(
        "{}|{}|{}",
        details.summary.name,
        members.join("+"),
        details.can_send
    ))
}

fn read(room: &str, thread: &str) -> Result<String, String> {
    let timeline = chat::read(
        room,
        optional(thread).as_deref(),
        &chat::Position::Newest,
        50,
    )
    .map_err(errors!(types))?;
    Ok(lines(&timeline.events))
}

fn find(needle: &str) -> Result<String, String> {
    let found = chat::find(None, needle, None, 20).map_err(errors!(types))?;
    Ok(lines(&found.events))
}

fn mark(room: &str, event: &str) -> Result<String, String> {
    let marks = [chat::Mark {
        room: room.to_owned(),
        event: event.to_owned(),
    }];
    chat::mark_read(&marks).map_err(errors!(types))?;
    Ok(String::new())
}

fn changes(token: &str) -> Result<String, String> {
    let found = chat::changes_since(optional(token).as_deref()).map_err(errors!(types))?;
    Ok(format!("{}#{}", found.token, found.rooms.join(",")))
}

fn send(room: &str, words: &str) -> Result<String, String> {
    let message = chat::Message {
        room: room.to_owned(),
        content: chat::Content::Text(words.to_owned()),
        thread: None,
        reply_to: None,
        mentions: Vec::new(),
        key: "one".to_owned(),
    };
    let sent = chat::send(&[message]).map_err(errors!(types))?;
    Ok(sent.join(","))
}

fn active(room: &str) -> Result<String, String> {
    let found = calls::active(&[room.to_owned()]).map_err(errors!(types))?;
    let shown: Vec<String> = found
        .iter()
        .flat_map(|call| &call.participants)
        .map(|one| format!("{}/{}", one.person, one.device))
        .collect();
    Ok(shown.join(","))
}

pub fn chatting(step: &[&str]) -> Option<Result<String, String>> {
    Some(match step {
        ["rooms"] => rooms(),
        ["room", room] => open(room),
        ["timeline", room, thread] => read(room, thread),
        ["find", needle] => find(needle),
        ["mark", room, event] => mark(room, event),
        ["chat-changes", token] => changes(token),
        ["say", room, words] => send(room, words),
        ["typing", room] => chat::set_typing(room, true)
            .map(|()| String::new())
            .map_err(errors!(types)),
        ["calls", room] => active(room),
        ["call-join", room] => calls::join(room)
            .map(|ticket| ticket.id.len().to_string())
            .map_err(errors!(types)),
        ["call-leave", room] => calls::leave(room)
            .map(|()| String::new())
            .map_err(errors!(types)),
        ["", ..] => Err(failed("invalid", "step")),
        _ => return None,
    })
}
