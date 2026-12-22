use acloud_core::capabilities::{
    Capabilities, Invocation,
    sql::{SqlHost, SqlSession},
};
use acloud_runtime::{Fault, PlatformRequest, PlatformSession, Val};
use async_trait::async_trait;

use crate::{access, convert::malformed, sql, unavailable};

struct Ready {
    invocation: Invocation,
    sql: SqlSession,
}

pub(crate) struct Session {
    capabilities: Capabilities,
    ready: Result<Ready, Fault>,
}

impl Session {
    pub(crate) fn new(
        capabilities: Capabilities,
        host: &SqlHost,
        invocation: Result<Invocation, Fault>,
    ) -> Self {
        let ready = invocation.map(|invocation| Ready {
            sql: host.session(&invocation),
            invocation,
        });
        Self {
            capabilities,
            ready,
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
            "sql" => sql::call(&mut ready.sql, function, args).await,
            "transactions" => sql::transaction(&mut ready.sql, function, args).await,
            _ => Err(malformed()),
        }
    }

    fn holds_transaction(&self) -> bool {
        self.ready
            .as_ref()
            .is_ok_and(|ready| ready.sql.holds_transaction())
    }

    async fn close(&mut self) {
        if let Ok(ready) = self.ready.as_mut() {
            ready.sql.close().await;
        }
    }
}
