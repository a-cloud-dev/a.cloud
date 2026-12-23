mod show;
mod write;

use acloud_core::capabilities::{CallBlobs, Capabilities, ChatPosition, Invocation};
use acloud_runtime::{Fault, Val};

use crate::convert::{
    listed, malformed, number, optional, optional_text, record, string, text, texts,
};
use crate::fault;

fn position(value: &Val) -> Result<ChatPosition, Fault> {
    match value {
        Val::Variant(name, None) if name == "newest" => Ok(ChatPosition::Newest),
        Val::Variant(name, Some(at)) => {
            let at = text(at)?.to_owned();
            match name.as_str() {
                "before" => Ok(ChatPosition::Before(at)),
                "after" => Ok(ChatPosition::After(at)),
                "around" => Ok(ChatPosition::Around(at)),
                _ => Err(malformed()),
            }
        }
        _ => Err(malformed()),
    }
}

async fn read(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let answered = match (function, args) {
        ("rooms", [after, limit]) => capabilities
            .chat_rooms(invocation, optional_text(after)?, number(limit)?)
            .await
            .map(|page| {
                record(vec![
                    ("items", listed(page.items, show::room)),
                    ("next", optional(page.next.map(string))),
                ])
            }),
        ("summaries", [rooms]) => capabilities
            .chat_summaries(invocation, &texts(rooms)?)
            .await
            .map(|found| listed(found, show::room)),
        ("open", [room]) => capabilities
            .chat_room(invocation, text(room)?)
            .await
            .map(show::details),
        ("read", [room, thread, wanted, limit]) => capabilities
            .chat_timeline(
                invocation,
                text(room)?,
                optional_text(thread)?,
                &position(wanted)?,
                number(limit)?,
            )
            .await
            .map(show::timeline),
        ("events", [ids]) => capabilities
            .chat_events(invocation, &texts(ids)?)
            .await
            .map(|found| listed(found, show::event)),
        ("find", [room, needle, after, limit]) => capabilities
            .chat_find(
                invocation,
                optional_text(room)?,
                text(needle)?,
                optional_text(after)?,
                number(limit)?,
            )
            .await
            .map(show::timeline),
        ("changes-since", [token]) => capabilities
            .chat_changes(invocation, optional_text(token)?)
            .await
            .map(show::changes),
        ("who-types", [room]) => capabilities
            .chat_who_types(invocation, text(room)?)
            .await
            .map(|found| listed(found, string)),
        _ => return Err(malformed()),
    };
    answered.map(Some).map_err(fault)
}

pub(crate) async fn call(
    capabilities: &Capabilities,
    invocation: &Invocation,
    call: &mut CallBlobs,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match function {
        "rooms" | "summaries" | "open" | "read" | "events" | "find" | "changes-since"
        | "who-types" => read(capabilities, invocation, function, args).await,
        "open-media" => match args {
            [uri] => capabilities
                .chat_open_media(invocation, text(uri)?, call)
                .await
                .map(|found| Some(crate::blobs::shown(found)))
                .map_err(fault),
            _ => Err(malformed()),
        },
        "create" | "send" | "edit" | "react" | "redact" => {
            write::messages(capabilities, invocation, call, function, args).await
        }
        _ => write::room(capabilities, invocation, call, function, args).await,
    }
}
