use acloud_core::calendar::{BusyStatus, PersonBusy};
use acloud_core::capabilities::{Capabilities, Invocation};
use acloud_runtime::{Fault, Val};

use crate::convert::{malformed, number, record, string, texts};
use crate::fault;
use crate::shown::{self, listed};
use crate::wanted;

fn busy(found: PersonBusy) -> Val {
    let spans = listed(found.intervals, |interval| {
        record(vec![
            ("start", Val::S64(interval.start_ms.div_euclid(1000))),
            ("end", Val::S64(interval.end_ms.div_euclid(1000))),
            (
                "tentative",
                Val::Bool(interval.status == BusyStatus::Tentative),
            ),
        ])
    });
    record(vec![
        ("person", string(found.user_id.to_string())),
        ("name", string(found.name)),
        ("visible", Val::Bool(found.is_visible)),
        ("spans", spans),
    ])
}

fn people(value: &Val) -> Result<Vec<i64>, Fault> {
    texts(value)?
        .iter()
        .map(|id| id.parse().map_err(|_| malformed()))
        .collect()
}

pub(crate) async fn call(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let answer = match (function, args) {
        ("respond", [key, Val::Enum(response)]) => capabilities
            .respond(invocation, &wanted::key(key)?, &response.to_uppercase())
            .await
            .map(shown::applied),
        ("invitations", [Val::U32(limit)]) => capabilities
            .invitations(invocation, *limit)
            .await
            .map(|found| listed(found, shown::invitation)),
        ("addresses", [asked]) => capabilities
            .addresses(invocation, &people(asked)?)
            .await
            .map(|found| listed(found, string)),
        ("my-addresses", []) => capabilities
            .my_addresses(invocation)
            .await
            .map(|found| listed(found, string)),
        ("free-busy", [asked, start, end]) => capabilities
            .free_busy(invocation, &people(asked)?, number(start)?, number(end)?)
            .await
            .map(|found| listed(found, busy)),
        _ => return Err(malformed()),
    };
    answer.map(Some).map_err(fault)
}
