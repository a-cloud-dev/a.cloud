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
    match (function, args) {
        ("open", [name, about]) => {
            let hook = capabilities
                .webhooks
                .open(invocation, text(name)?, text(about)?)
                .await
                .map_err(fault)?;
            Ok(Some(record(vec![
                ("url", Val::String(hook.url)),
                ("secret", Val::String(hook.secret)),
            ])))
        }
        ("set-secret", [name, about, secret]) => capabilities
            .webhooks
            .set_secret(invocation, text(name)?, text(about)?, text(secret)?)
            .await
            .map(|()| None)
            .map_err(fault),
        ("close", [name, about]) => capabilities
            .webhooks
            .close(invocation, text(name)?, text(about)?)
            .await
            .map(|()| None)
            .map_err(fault),
        _ => Err(malformed()),
    }
}
