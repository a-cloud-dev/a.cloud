use acloud_core::capabilities::{Capabilities, Invocation};
use acloud_runtime::{Fault, Val};

use crate::convert::{malformed, record, text};
use crate::fault;

pub(crate) async fn call(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let ("list", [need]) = (function, args) else {
        return Err(malformed());
    };
    let need = text(need)?;
    let entries = capabilities.servers.of(invocation).await.map_err(fault)?;
    let listed = entries
        .into_iter()
        .filter(|entry| entry.need == need)
        .filter_map(|entry| {
            let port = u16::try_from(entry.port).ok()?;
            Some(record(vec![
                ("host", Val::String(entry.host)),
                ("port", Val::U16(port)),
            ]))
        })
        .collect();
    Ok(Some(Val::List(listed)))
}
