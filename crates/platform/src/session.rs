use std::time::{Duration, Instant};

use crate::{Host, PlatformTransaction};
use acloud_rights::Call as Invocation;
use acloud_rights::identity::Actor;
use acloud_runtime::{
    Caller, Fault, FaultKind, Lent, PlatformRequest, PlatformSession, PluginId, Press, Val,
};
use acloud_store::{Mode, Stores};
use async_trait::async_trait;

use crate::{
    access,
    blobs::wire::OpenBlobs,
    capability::{Rest, Routed, Routes, Turn},
    convert::{malformed, subject},
    fault, files, reading, unavailable,
};

const FILES_LOOKED_AT_AGAIN_AFTER: Duration = Duration::from_secs(3);

struct Ready {
    files_seen_open: Option<Instant>,
    invocation: Invocation,
    transaction: PlatformTransaction,
    read_only: bool,
    is_guest: bool,
    by_hand: Option<Press>,
    zone: String,
    caller: Option<String>,
    named: Option<Actor>,
}

pub(crate) struct Session {
    capabilities: Host,
    ready: Result<Ready, Fault>,
    blobs: OpenBlobs,
    routes: Routes,
    requests: u32,
    answered: Option<Vec<u8>>,
}

impl Session {
    pub(crate) fn new(
        capabilities: Host,
        host: &Stores,
        invocation: Result<Invocation, Fault>,
        (files, caller, chain): (Vec<String>, &Caller, &[PluginId]),
        routes: Routes,
    ) -> Self {
        let read_only = caller.read_only;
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
            is_guest: caller.is_guest,
            by_hand: caller.by_hand.clone(),
            zone: caller.zone.as_str().to_owned(),
            caller: calling(chain),
            named: None,
        });
        Self {
            capabilities,
            ready,
            blobs: OpenBlobs::given(files),
            routes,
            requests: 0,
            answered: None,
        }
    }
}

pub(crate) fn name_of(interface: &str) -> &str {
    let bare = interface.split('@').next().unwrap_or(interface);
    bare.rsplit('/').next().unwrap_or(bare)
}

async fn run(
    routed: &dyn Routed,
    ready: &mut Ready,
    (blobs, requests, answered): (&mut OpenBlobs, &mut u32, &mut Option<Vec<u8>>),
    (function, rest): (&str, Rest<'_>),
) -> Result<Option<Val>, Fault> {
    let mut turn = Turn {
        call: &ready.invocation,
        caller: ready.caller.as_deref(),
        is_guest: ready.is_guest,
        by_hand: ready.by_hand.as_ref(),
        zone: &ready.zone,
        transaction: &mut ready.transaction,
        blobs,
        requests,
        answered,
        named: &mut ready.named,
    };
    routed.run(&mut turn, ready.read_only, function, rest).await
}

async fn admit(
    capabilities: &Host,
    invocation: &Invocation,
    (zone, files_seen_open): (&str, &mut Option<Instant>),
    (interface, function, args): (&str, &str, &[Val]),
) -> Result<(), Fault> {
    let needs_files = interface == "files" || (interface == "live" && opens_a_file(function, args));
    let is_known = files_seen_open.is_some_and(|at| at.elapsed() < FILES_LOOKED_AT_AGAIN_AFTER);
    if needs_files && !is_known {
        let looked = Instant::now();
        let asked = capabilities.files.require_open_from(invocation, zone);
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
        let PlatformRequest {
            function,
            args,
            block,
            ..
        } = request;
        let interface = name_of(request.interface);
        let seen = &mut ready.files_seen_open;
        let place = (ready.zone.as_str(), seen);
        admit(capabilities, invocation, place, (interface, function, args)).await?;
        if let Some(routed) = self.routes.iter().find(|one| one.about().name == interface) {
            let shared = (&mut self.blobs, &mut self.requests, &mut self.answered);
            let carried = (function, Rest::of(args, block));
            return run(routed.as_ref(), ready, shared, carried).await;
        }
        if ready.read_only && !reading::allows(interface, function) {
            return Err(Fault::new(FaultKind::Denied, ""));
        }
        match interface {
            "authorization" => {
                let transaction = &mut ready.transaction;
                access::authorization(capabilities, transaction, invocation, function, args).await
            }
            "files" => {
                let call = files::wire::Call {
                    capabilities,
                    invocation,
                    in_transaction: ready.transaction.is_open(),
                    blobs: self.blobs.of_call(),
                    answered: &mut self.answered,
                };
                call.run(function, args).await
            }
            _ => Err(malformed()),
        }
    }

    fn take_block(&mut self) -> Option<Vec<u8>> {
        self.answered.take()
    }

    fn holds_transaction(&self) -> bool {
        self.ready
            .as_ref()
            .is_ok_and(|ready| ready.transaction.is_open())
    }

    async fn lend(&mut self, name: &str) -> Option<Lent> {
        let by = &self.ready.as_ref().ok()?.invocation;
        let blobs = &self.capabilities.blobs;
        self.blobs.lend(blobs, by, name).await
    }

    async fn close(&mut self) {
        if let Ok(ready) = self.ready.as_mut() {
            ready.transaction.close().await;
        }
        self.blobs.close(&self.capabilities.blobs).await;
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
