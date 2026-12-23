use acloud_core::capabilities::PlatformTransaction;
use acloud_runtime::{Fault, Val};

use crate::convert::{malformed, text};
use crate::fault;

pub(crate) async fn call(
    transaction: &mut PlatformTransaction,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("set", [name, value, host]) => transaction
            .set_secret(text(name)?, text(value)?, text(host)?)
            .await
            .map(|()| None)
            .map_err(fault),
        ("is-set", [name]) => transaction
            .has_secret(text(name)?)
            .await
            .map(|found| Some(Val::Bool(found)))
            .map_err(fault),
        ("remove", [name]) => transaction
            .remove_secret(text(name)?)
            .await
            .map(|()| None)
            .map_err(fault),
        _ => Err(malformed()),
    }
}
