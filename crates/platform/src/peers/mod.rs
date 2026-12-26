pub(crate) mod wire;
use sqlx::PgConnection;

use acloud_core::capabilities::{CapabilityError, CapabilityResult, Invocation};

const INSTALLED: &str = include_str!("../../sql/peer_installed.sql");

pub async fn is_installed(
    c: &mut PgConnection,
    by: &Invocation,
    peer: &str,
) -> CapabilityResult<bool> {
    let found: Option<(bool, bool)> = sqlx::query_as(INSTALLED)
        .bind(&by.scope)
        .bind(by.generation)
        .bind(&by.plugin)
        .bind(&by.digest)
        .bind(peer)
        .fetch_optional(c)
        .await?;
    match found {
        None => Err(CapabilityError::Denied),
        Some((false, _)) => Err(CapabilityError::Invalid(
            "the plugin does not name this app under peers".into(),
        )),
        Some((true, is_installed)) => Ok(is_installed),
    }
}
