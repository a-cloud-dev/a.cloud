use std::collections::BTreeSet;

use crate::error::Result;

use super::artifacts::ComponentStaging;
use super::interface::Interface;
use super::resolve::MAX_COMPONENT_INTERFACES;

const ALARM_HANDLER: &str = "acloud:platform/alarm-handler@1.0.0";

pub(super) fn check_alarms(staging: &ComponentStaging<'_>) -> Result<()> {
    let is_subscribed = staging.manifest["subscriptions"]
        .as_array()
        .is_some_and(|all| {
            all.iter()
                .any(|one| one["source"] == "platform" && one["name"] == "collection.alarm")
        });
    let is_exported = staging.exports.iter().any(|one| one == ALARM_HANDLER);
    if is_subscribed == is_exported {
        return Ok(());
    }
    Err(crate::Error::invalid(
        "subscriptions",
        if is_subscribed {
            "a subscription to platform/collection.alarm needs the export acloud:platform/alarm-handler@1.0.0"
        } else {
            "the export acloud:platform/alarm-handler@1.0.0 needs a subscription to platform/collection.alarm"
        },
    ))
}

const WEBHOOK_HANDLER: &str = "acloud:platform/webhook-handler@1.0.0";

pub(super) fn check_webhooks(staging: &ComponentStaging<'_>) -> Result<()> {
    let is_named = staging.manifest["webhooks"]
        .as_object()
        .is_some_and(|all| !all.is_empty());
    let is_exported = staging.exports.iter().any(|one| one == WEBHOOK_HANDLER);
    if is_named == is_exported {
        return Ok(());
    }
    Err(crate::Error::invalid(
        "webhooks",
        "[webhooks] and the export acloud:platform/webhook-handler@1.0.0 need each other",
    ))
}

const SERVERS_SCOPE: &str = "acloud:platform/servers";

pub(super) fn check_servers(staging: &ComponentStaging<'_>) -> Result<()> {
    let is_named = staging.manifest["servers"]
        .as_object()
        .is_some_and(|all| !all.is_empty());
    let is_asked = staging.manifest["capabilities"]["scopes"]
        .as_array()
        .is_some_and(|all| all.iter().any(|one| one == SERVERS_SCOPE));
    if !is_named || is_asked {
        return Ok(());
    }
    Err(crate::Error::invalid(
        "servers",
        "[servers] needs the right: add acloud:platform/servers to capabilities.scopes",
    ))
}

pub(super) fn check_interfaces(staging: &ComponentStaging<'_>) -> Result<()> {
    let imports: Vec<&str> = staging
        .imports
        .iter()
        .map(|i| i.interface.as_str())
        .collect();
    let exports: Vec<&str> = staging.exports.iter().map(String::as_str).collect();
    for list in [imports, exports] {
        let unique: BTreeSet<&str> = list.iter().copied().collect();
        if list.len() > MAX_COMPONENT_INTERFACES
            || unique.len() != list.len()
            || list.iter().any(|id| Interface::parse(id).is_none())
        {
            return Err(crate::Error::invalid(
                "interfaces",
                "expected at most 64 distinct versioned WIT interfaces",
            ));
        }
    }
    Ok(())
}
