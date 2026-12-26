use std::sync::Arc;
use std::time::{Duration, Instant};

use acloud_core::capabilities::{Capabilities, Invocation, PlatformTransaction};
use acloud_runtime::{Fault, FaultKind, PlatformRequest, PlatformSession, PluginId, Val};
use acloud_store::{Mode, Stores};
use async_trait::async_trait;

use crate::{
    access,
    blobs::Blobs,
    capability::{Routed, Routes, Turn},
    convert::{malformed, optional, string, subject},
    directory, fault, files,
    http::{Exchange, Gateway},
    live, notifications, outgoing, reading, search, servers, sql, unavailable, webhooks, work,
};

const FILES_LOOKED_AT_AGAIN_AFTER: Duration = Duration::from_secs(3);

struct Ready {
    files_seen_open: Option<Instant>,
    invocation: Invocation,
    transaction: PlatformTransaction,
    read_only: bool,
    zone: String,
    caller: Option<String>,
}

pub(crate) struct Session {
    capabilities: Capabilities,
    ready: Result<Ready, Fault>,
    blobs: Blobs,
    gateway: Arc<Gateway>,
    routes: Routes,
    requests: u32,
}

impl Session {
    pub(crate) fn new(
        capabilities: Capabilities,
        host: &Stores,
        invocation: Result<Invocation, Fault>,
        (files, read_only, zone, chain): (Vec<String>, bool, &str, &[PluginId]),
        (gateway, routes): (Arc<Gateway>, Routes),
    ) -> Self {
        let mode = if read_only {
            Mode::ReadOnly
        } else {
            Mode::Write
        };
        let ready = invocation.map(|invocation| Ready {
            files_seen_open: None,
            transaction: PlatformTransaction::new(
                capabilities.clone(),
                invocation.clone(),
                host.session(&invocation.plugin, &invocation.tenant, mode),
            ),
            invocation,
            read_only,
            zone: zone.to_owned(),
            caller: calling(chain),
        });
        Self {
            capabilities,
            ready,
            blobs: Blobs::given(files),
            gateway,
            routes,
            requests: 0,
        }
    }
}

pub(crate) fn name_of(interface: &str) -> &str {
    let bare = interface.split('@').next().unwrap_or(interface);
    bare.rsplit('/').next().unwrap_or(bare)
}

async fn shared(
    name: &str,
    capabilities: &Capabilities,
    invocation: &Invocation,
    (function, args): (&str, &[Val]),
) -> Result<Option<Val>, Fault> {
    match name {
        "identity" => access::identity(capabilities, invocation, function, args).await,
        "config" => access::config(capabilities, invocation, function, args).await,
        "peers" => access::peers(capabilities, invocation, function, args).await,
        "directory" => directory::call(capabilities, invocation, function, args).await,
        "servers" => servers::call(capabilities, invocation, function, args).await,
        "webhooks" => webhooks::call(capabilities, invocation, function, args).await,
        _ => Err(malformed()),
    }
}

async fn content(
    name: &str,
    transaction: &mut PlatformTransaction,
    held: live::Call<'_>,
    (function, args): (&str, &[Val]),
) -> Result<Option<Val>, Fault> {
    if name == "live" {
        return live::call(transaction, held, function, args).await;
    }
    let call = files::Call {
        capabilities: held.capabilities,
        invocation: held.invocation,
        in_transaction: transaction.is_open(),
        blobs: held.blobs,
    };
    call.run(function, args).await
}

async fn run(
    routed: &dyn Routed,
    capabilities: &Capabilities,
    ready: &mut Ready,
    (function, args): (&str, &[Val]),
) -> Result<Option<Val>, Fault> {
    let mut turn = Turn {
        host: capabilities,
        call: &ready.invocation,
        transaction: &mut ready.transaction,
    };
    routed.run(&mut turn, ready.read_only, function, args).await
}

async fn admit(
    capabilities: &Capabilities,
    invocation: &Invocation,
    (read_only, zone, files_seen_open): (bool, &str, &mut Option<Instant>),
    (interface, function, args): (&str, &str, &[Val]),
) -> Result<(), Fault> {
    if read_only && !reading::allows(interface, function, args) {
        return Err(Fault::new(FaultKind::Denied, ""));
    }
    let needs_files = interface == "files" || (interface == "live" && opens_a_file(function, args));
    let is_known = files_seen_open.is_some_and(|at| at.elapsed() < FILES_LOOKED_AT_AGAIN_AFTER);
    if needs_files && !is_known {
        let looked = Instant::now();
        let asked = capabilities.require_files_from(invocation, zone);
        asked.await.map_err(fault)?;
        *files_seen_open = Some(looked);
    }
    Ok(())
}

#[async_trait]
impl PlatformSession for Session {
    async fn call(&mut self, request: PlatformRequest<'_>) -> Result<Option<Val>, Fault> {
        let ready = self.ready.as_mut().map_err(|_| unavailable())?;
        let (capabilities, invocation) = (&self.capabilities, &ready.invocation);
        let PlatformRequest { function, args, .. } = request;
        let interface = name_of(request.interface);
        if let Some(routed) = self.routes.iter().find(|one| one.about().name == interface) {
            return run(routed.as_ref(), capabilities, ready, (function, args)).await;
        }
        let seen = &mut ready.files_seen_open;
        let place = (ready.read_only, ready.zone.as_str(), seen);
        admit(capabilities, invocation, place, (interface, function, args)).await?;
        match interface {
            "authorization" => {
                access::authorization(capabilities, invocation, function, args).await
            }
            "log" => access::log(invocation, function, args),
            "sql" => sql::call(&mut ready.transaction, function, args).await,
            "transactions" => sql::transaction(&mut ready.transaction, function, args).await,
            "events" => work::events(&mut ready.transaction, function, args).await,
            "jobs" => work::jobs(&mut ready.transaction, function, args).await,
            "notifications" => notifications::call(&mut ready.transaction, function, args).await,
            "search" => search::call(&mut ready.transaction, function, args).await,
            "http-client" => {
                if ready.transaction.is_open() {
                    return Err(Fault::new(FaultKind::Invalid, "not inside a transaction"));
                }
                let exchange = Exchange {
                    capabilities,
                    invocation,
                    blobs: self.blobs.of_call(),
                    used: &mut self.requests,
                };
                self.gateway.call(exchange, function, args).await
            }
            name @ ("files" | "live") => {
                let held = live::Call {
                    capabilities,
                    invocation,
                    blobs: self.blobs.of_call(),
                };
                content(name, &mut ready.transaction, held, (function, args)).await
            }
            "identity" if function == "caller" => {
                Ok(Some(optional(ready.caller.clone().map(string))))
            }
            name @ ("identity" | "config" | "peers" | "directory" | "servers" | "webhooks") => {
                shared(name, capabilities, invocation, (function, args)).await
            }
            "mail-submission" => {
                let call = self.blobs.of_call();
                outgoing::call(capabilities, invocation, call, function, args).await
            }
            "blobs" => {
                let transaction = &mut ready.transaction;
                self.blobs
                    .call(capabilities, invocation, transaction, function, args)
                    .await
            }
            _ => Err(malformed()),
        }
    }

    fn holds_transaction(&self) -> bool {
        self.ready
            .as_ref()
            .is_ok_and(|ready| ready.transaction.is_open())
    }

    async fn close(&mut self) {
        if let Ok(ready) = self.ready.as_mut() {
            ready.transaction.close().await;
        }
        self.blobs.close(&self.capabilities).await;
    }
}

fn opens_a_file(function: &str, args: &[Val]) -> bool {
    matches!(function, "read" | "seed" | "revert" | "clear")
        && args
            .first()
            .is_some_and(|about| subject(about).is_ok_and(|(kind, _)| kind == "file"))
}

fn calling(chain: &[PluginId]) -> Option<String> {
    let before = chain.len().checked_sub(2)?;
    chain.get(before).map(|plugin| plugin.as_str().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_caller_is_the_plugin_before_this_one_in_the_chain() {
        let chain = ["a", "b", "c"].map(PluginId::new);

        assert_eq!(calling(&chain), Some("b".to_owned()));
        assert_eq!(calling(&chain[..1]), None);
        assert_eq!(calling(&[]), None);
    }
}
