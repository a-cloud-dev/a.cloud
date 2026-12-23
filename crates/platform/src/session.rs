use acloud_core::capabilities::{Capabilities, Invocation, PlatformTransaction, sql::SqlHost};
use acloud_runtime::{Fault, PlatformRequest, PlatformSession, Val};
use async_trait::async_trait;

use crate::{
    access, blobs::Blobs, calls, chat, convert::malformed, directory, live, mail, notifications,
    search, sql, unavailable, work,
};

struct Ready {
    invocation: Invocation,
    transaction: PlatformTransaction,
}

pub(crate) struct Session {
    capabilities: Capabilities,
    ready: Result<Ready, Fault>,
    blobs: Blobs,
}

impl Session {
    pub(crate) fn new(
        capabilities: Capabilities,
        host: &SqlHost,
        invocation: Result<Invocation, Fault>,
        files: Vec<String>,
    ) -> Self {
        let ready = invocation.map(|invocation| Ready {
            transaction: PlatformTransaction::new(
                capabilities.clone(),
                invocation.clone(),
                host.session(&invocation),
            ),
            invocation,
        });
        Self {
            capabilities,
            ready,
            blobs: Blobs::given(files),
        }
    }
}

fn name_of(interface: &str) -> &str {
    let bare = interface.split('@').next().unwrap_or(interface);
    bare.rsplit('/').next().unwrap_or(bare)
}

#[async_trait]
impl PlatformSession for Session {
    async fn call(&mut self, request: PlatformRequest<'_>) -> Result<Option<Val>, Fault> {
        let ready = self.ready.as_mut().map_err(|_| unavailable())?;
        let (capabilities, invocation) = (&self.capabilities, &ready.invocation);
        let PlatformRequest { function, args, .. } = request;
        match name_of(request.interface) {
            "identity" => access::identity(capabilities, invocation, function, args).await,
            "authorization" => {
                access::authorization(capabilities, invocation, function, args).await
            }
            "config" => access::config(capabilities, invocation, function, args).await,
            "log" => access::log(invocation, function, args),
            "sql" => sql::call(&mut ready.transaction, function, args).await,
            "transactions" => sql::transaction(&mut ready.transaction, function, args).await,
            "events" => work::events(&mut ready.transaction, function, args).await,
            "jobs" => work::jobs(&mut ready.transaction, function, args).await,
            "notifications" => notifications::call(&mut ready.transaction, function, args).await,
            "directory" => directory::call(capabilities, invocation, function, args).await,
            "search" => search::call(&mut ready.transaction, function, args).await,
            "live" => live::call(&mut ready.transaction, function, args).await,
            "calls" => calls::call(capabilities, invocation, function, args).await,
            "chat" => {
                let call = self.blobs.of_call();
                chat::call(capabilities, invocation, call, function, args).await
            }
            "mail" => {
                let call = self.blobs.of_call();
                mail::call(capabilities, invocation, call, function, args).await
            }
            "mail-submission" => {
                let call = self.blobs.of_call();
                mail::submission(capabilities, invocation, call, function, args).await
            }
            "mail-delivery" => mail::delivery(capabilities, invocation, function, args).await,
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
