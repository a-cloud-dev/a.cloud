use std::sync::Arc;

use acloud_core::capabilities::{
    CallBlobs, Capabilities, Invocation, PlatformTransaction, sql::SqlHost,
};
use acloud_runtime::{Fault, FaultKind, PlatformRequest, PlatformSession, Val};
use async_trait::async_trait;

use crate::{
    access,
    blobs::Blobs,
    calls, chat, collections,
    convert::malformed,
    directory, files,
    http::{Exchange, Gateway},
    live, mail, notifications, reading, search, secrets, servers, sql, unavailable, webhooks, work,
};

struct Ready {
    invocation: Invocation,
    transaction: PlatformTransaction,
    read_only: bool,
}

pub(crate) struct Session {
    capabilities: Capabilities,
    ready: Result<Ready, Fault>,
    blobs: Blobs,
    gateway: Arc<Gateway>,
    requests: u32,
}

impl Session {
    pub(crate) fn new(
        capabilities: Capabilities,
        host: &SqlHost,
        invocation: Result<Invocation, Fault>,
        (files, read_only): (Vec<String>, bool),
        gateway: Arc<Gateway>,
    ) -> Self {
        let ready = invocation.map(|invocation| Ready {
            transaction: PlatformTransaction::new(
                capabilities.clone(),
                invocation.clone(),
                host.session(&invocation).reading_only(read_only),
            ),
            invocation,
            read_only,
        });
        Self {
            capabilities,
            ready,
            blobs: Blobs::given(files),
            gateway,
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
        "directory" => directory::call(capabilities, invocation, function, args).await,
        "collections" => collections::call(capabilities, invocation, function, args).await,
        "servers" => servers::call(capabilities, invocation, function, args).await,
        "webhooks" => webhooks::call(capabilities, invocation, function, args).await,
        _ => Err(malformed()),
    }
}

async fn messaging(
    name: &str,
    capabilities: &Capabilities,
    invocation: &Invocation,
    call: &mut CallBlobs,
    (function, args): (&str, &[Val]),
) -> Result<Option<Val>, Fault> {
    match name {
        "calls" => calls::call(capabilities, invocation, function, args).await,
        "chat" => chat::call(capabilities, invocation, call, function, args).await,
        "mail" => mail::call(capabilities, invocation, call, function, args).await,
        "mail-submission" => mail::submission(capabilities, invocation, call, function, args).await,
        "mail-delivery" => mail::delivery(capabilities, invocation, function, args).await,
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

#[async_trait]
impl PlatformSession for Session {
    async fn call(&mut self, request: PlatformRequest<'_>) -> Result<Option<Val>, Fault> {
        let ready = self.ready.as_mut().map_err(|_| unavailable())?;
        let (capabilities, invocation) = (&self.capabilities, &ready.invocation);
        let PlatformRequest { function, args, .. } = request;
        let interface = name_of(request.interface);
        if ready.read_only && !reading::allows(interface, function, args) {
            return Err(Fault::new(FaultKind::Denied, ""));
        }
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
            "secrets" if function == "sign-jwt" => {
                secrets::sign(capabilities, invocation, args).await
            }
            "secrets" => secrets::call(&mut ready.transaction, function, args).await,
            name @ ("identity" | "config" | "directory" | "collections" | "servers"
            | "webhooks") => shared(name, capabilities, invocation, (function, args)).await,
            name @ ("calls" | "chat" | "mail" | "mail-submission" | "mail-delivery") => {
                let call = self.blobs.of_call();
                messaging(name, capabilities, invocation, call, (function, args)).await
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
