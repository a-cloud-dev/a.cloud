use acloud_core::capabilities::{Capabilities, Invocation};
use acloud_runtime::{Fault, Val};

use crate::convert::{malformed, number, optional_text, text, texts};
use crate::fault;
use crate::shown::{self, listed};
use crate::wanted;

pub(crate) async fn call(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match function {
        "all" | "entries" | "categories" | "objects" | "get" | "between" | "changes" => {
            read(capabilities, invocation, function, args).await
        }
        "apply" => match args {
            [operations] => capabilities
                .apply_operations(invocation, &wanted::operations(operations)?)
                .await
                .map(|applied| Some(shown::applied(applied)))
                .map_err(fault),
            _ => Err(malformed()),
        },
        "apply-quietly" => match args {
            [operations] => capabilities
                .apply_quietly(invocation, &wanted::operations(operations)?)
                .await
                .map(|applied| Some(shown::applied(applied)))
                .map_err(fault),
            _ => Err(malformed()),
        },
        _ => manage(capabilities, invocation, function, args).await,
    }
}

async fn read(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let answer = match (function, args) {
        ("all", [kind]) => capabilities
            .collections(invocation, wanted::kind(kind)?)
            .await
            .map(|found| listed(found, shown::collection)),
        ("entries", [ids, filter, after, Val::U32(limit)]) => capabilities
            .entries(
                invocation,
                &texts(ids)?,
                &wanted::filter(filter)?,
                optional_text(after)?,
                *limit,
            )
            .await
            .map(shown::entry_page),
        ("categories", [ids]) => capabilities
            .categories(invocation, &texts(ids)?)
            .await
            .map(|found| listed(found, shown::category)),
        ("objects", [id, after, Val::U32(limit)]) => capabilities
            .objects(invocation, text(id)?, optional_text(after)?, *limit)
            .await
            .map(shown::page),
        ("get", [keys]) => capabilities
            .fetched(invocation, &wanted::keys(keys)?)
            .await
            .map(shown::fetched),
        ("between", [ids, start, end, after]) => capabilities
            .between(
                invocation,
                &texts(ids)?,
                (number(start)?, number(end)?),
                optional_text(after)?,
            )
            .await
            .map(shown::span),
        ("changes", [id, since, Val::U32(limit)]) => capabilities
            .collection_changes(invocation, text(id)?, optional_text(since)?, *limit)
            .await
            .map(shown::changes),
        _ => return Err(malformed()),
    };
    answer.map(Some).map_err(fault)
}

async fn manage(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let answer = match (function, args) {
        ("create", [kind, details]) => capabilities
            .create_collection(invocation, wanted::kind(kind)?, wanted::details(details)?)
            .await
            .map(|made| Some(shown::collection(made))),
        ("update", [id, details]) => capabilities
            .update_collection(invocation, text(id)?, wanted::details(details)?)
            .await
            .map(|made| Some(shown::collection(made))),
        ("delete", [id]) => capabilities
            .delete_collection(invocation, text(id)?)
            .await
            .map(|()| None),
        ("shares", [id]) => capabilities
            .collection_shares(invocation, text(id)?)
            .await
            .map(|found| Some(listed(found, shown::share))),
        ("grant", [id, grantee, role]) => capabilities
            .share_collection(
                invocation,
                text(id)?,
                wanted::grantee(grantee)?,
                wanted::role(role)?,
            )
            .await
            .map(|made| Some(shown::share(made))),
        ("revoke", [id, share]) => capabilities
            .unshare_collection(invocation, text(id)?, text(share)?)
            .await
            .map(|()| None),
        ("leave", [id]) => capabilities
            .leave_collection(invocation, text(id)?)
            .await
            .map(|()| None),
        _ => return Err(malformed()),
    };
    answer.map_err(fault)
}
