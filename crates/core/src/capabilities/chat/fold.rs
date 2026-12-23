use serde_json::Value;
use sqlx::FromRow;

use super::events::{ChatEvent, ChatReaction, Faces, Row, text_at};
use crate::chat::localpart;

#[derive(FromRow)]
pub(super) struct Related {
    pub(super) event_id: String,
    pub(super) event_type: String,
    pub(super) sender: String,
    pub(super) content: String,
    pub(super) target: String,
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn react(event: &mut ChatEvent, found: &Related, key: &str, faces: &Faces, user: i64) {
    let face = faces.get(&localpart(&found.sender));
    let name = face.map_or_else(|| found.sender.clone(), |face| face.name.clone());
    let own = face
        .is_some_and(|face| face.person == user)
        .then(|| found.event_id.clone());
    match event.reactions.iter_mut().find(|known| known.key == key) {
        Some(known) => {
            known.count += 1;
            known.people.push(name);
            known.own = own.or_else(|| known.own.take());
        }
        None => event.reactions.push(ChatReaction {
            key: key.to_owned(),
            count: 1,
            people: vec![name],
            own,
        }),
    }
}

fn apply(event: &mut ChatEvent, found: &Related, faces: &Faces, user: i64) {
    let content = parsed(&found.content);
    match text_at(&content, "/m.relates_to/rel_type") {
        Some("m.annotation") if found.event_type == "m.reaction" => {
            if let Some(key) = text_at(&content, "/m.relates_to/key") {
                react(event, found, key, faces, user);
            }
        }
        Some("m.replace") if found.sender == event.sender && !event.is_redacted => {
            if let Some(newer) = content.get("m.new_content") {
                event.content = Some(newer.to_string());
                event.is_edited = true;
            }
        }
        Some("m.thread") => event.replies += 1,
        _ => {}
    }
}

fn shown(row: Row, faces: &Faces) -> ChatEvent {
    let content = parsed(&row.content);
    let face = faces.get(&localpart(&row.sender));
    let thread = text_at(&content, "/m.relates_to/rel_type")
        .filter(|kind| *kind == "m.thread")
        .and_then(|_| text_at(&content, "/m.relates_to/event_id"))
        .map(str::to_owned);
    let reply_to = text_at(&content, "/m.relates_to/m.in_reply_to/event_id").map(str::to_owned);
    let is_encrypted = row.event_type == "m.room.encrypted";
    ChatEvent {
        id: row.event_id,
        room: row.room_id,
        cursor: row.stream_pos.unsigned_abs(),
        person: face.map(|face| face.person.to_string()),
        sender_name: face.map_or_else(|| row.sender.clone(), |face| face.name.clone()),
        sender: row.sender,
        kind: row.event_type,
        state_key: row.state_key,
        content: (!is_encrypted && !row.is_redacted).then_some(row.content),
        is_redacted: row.is_redacted,
        is_encrypted,
        at: row.origin_server_ts.unsigned_abs(),
        transaction: row.txn_id,
        thread,
        reply_to,
        ..ChatEvent::default()
    }
}

pub(super) fn fold(
    rows: Vec<Row>,
    related: &[Related],
    faces: &Faces,
    user: i64,
) -> Vec<ChatEvent> {
    rows.into_iter()
        .map(|row| {
            let mut event = shown(row, faces);
            let id = event.id.clone();
            for found in related.iter().filter(|found| found.target == id) {
                apply(&mut event, found, faces, user);
            }
            event
        })
        .collect()
}
