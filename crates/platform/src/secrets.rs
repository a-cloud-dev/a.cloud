use acloud_core::capabilities::{Capabilities, Invocation, PlatformTransaction};
use acloud_runtime::{Fault, Val};

use crate::convert::{bytes, list, malformed, text};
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

pub(crate) fn signs(function: &str) -> bool {
    matches!(function, "sign-jwt" | "sign" | "public-key")
}

pub(crate) async fn sign(
    capabilities: &Capabilities,
    invocation: &Invocation,
    (function, args): (&str, &[Val]),
) -> Result<Option<Val>, Fault> {
    let done = match (function, args) {
        ("sign-jwt", [name, claims]) => capabilities
            .secrets
            .sign_jwt(invocation, text(name)?, text(claims)?)
            .await
            .map(Val::String),
        ("sign", [name, content]) => capabilities
            .keys
            .sign(invocation, text(name)?, bytes(list(content)?)?)
            .await
            .map(|signature| Val::List(signature.into_iter().map(Val::U8).collect())),
        ("public-key", [name]) => capabilities
            .keys
            .public(invocation, text(name)?)
            .await
            .map(Val::String),
        _ => return Err(malformed()),
    };
    done.map(Some).map_err(fault)
}
