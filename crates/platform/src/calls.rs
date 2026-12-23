use acloud_core::capabilities::{Capabilities, ChatCall, ChatCallTicket, Invocation};
use acloud_runtime::{Fault, Val};

use crate::convert::{listed, malformed, record, string, text, texts};
use crate::fault;

fn call_of(found: ChatCall) -> Val {
    let participants = listed(found.participants, |caller| {
        record(vec![
            ("person", string(caller.person)),
            ("device", string(caller.device)),
        ])
    });
    record(vec![
        ("room", string(found.room)),
        ("participants", participants),
    ])
}

fn ticket(found: ChatCallTicket) -> Val {
    record(vec![
        ("id", string(found.id)),
        (
            "expires-at",
            Val::U64(u64::try_from(found.expires_at).unwrap_or_default()),
        ),
    ])
}

pub(crate) async fn call(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let answered = match (function, args) {
        ("available", []) => capabilities
            .calls_available(invocation)
            .await
            .map(|is_on| Some(Val::Bool(is_on))),
        ("active", [rooms]) => capabilities
            .calls_active(invocation, &texts(rooms)?)
            .await
            .map(|found| Some(listed(found, call_of))),
        ("join", [room]) => capabilities
            .calls_join(invocation, text(room)?)
            .await
            .map(|found| Some(ticket(found))),
        ("leave", [room]) => capabilities
            .calls_leave(invocation, text(room)?)
            .await
            .map(|()| None),
        _ => return Err(malformed()),
    };
    answered.map_err(fault)
}
