use acloud_core::capabilities::{self as core, CapabilityResult, Invocation};
use acloud_runtime::Val;
use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Turn, calls};
use crate::convert::record;

calls! { pub(crate) enum ServerCall {
    reading "list" => List { need: String },
} }

pub(crate) struct Servers {
    pub(crate) servers: core::Servers,
}

#[async_trait]
impl Capability for Servers {
    const ABOUT: About = About {
        name: "servers",
        wit: include_str!("../../wit/servers.wit"),
    };
    type Call = ServerCall;

    async fn call(&self, turn: &mut Turn<'_>, call: ServerCall) -> Answer {
        let ServerCall::List { need } = call;
        Ok(Some(self.listed(turn.call, &need).await?))
    }
}

impl Servers {
    async fn listed(&self, by: &Invocation, need: &str) -> CapabilityResult<Val> {
        let listed = self
            .servers
            .of(by)
            .await?
            .into_iter()
            .filter(|entry| entry.need == need)
            .filter_map(|entry| {
                let port = u16::try_from(entry.port).ok()?;
                Some(record(vec![
                    ("host", Val::String(entry.host)),
                    ("port", Val::U16(port)),
                ]))
            })
            .collect();
        Ok(Val::List(listed))
    }
}
