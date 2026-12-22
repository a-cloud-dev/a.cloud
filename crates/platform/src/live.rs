use acloud_core::capabilities::PlatformTransaction;
use acloud_runtime::{Fault, Val};

use crate::convert::{malformed, subject};
use crate::fault;

pub(crate) async fn call(
    transaction: &mut PlatformTransaction,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("changed", [about]) => {
            let (kind, id) = subject(about)?;
            transaction
                .changed(&kind, &id)
                .await
                .map(|()| None)
                .map_err(fault)
        }
        _ => Err(malformed()),
    }
}
