use acloud_core::capabilities::{Capabilities, peers};
use acloud_runtime::Val;
use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Turn, calls};

calls! { pub(crate) enum PeerCall {
    reading "is-installed" => IsInstalled { plugin: String },
} }

pub(crate) struct Peers {
    pub(crate) host: Capabilities,
}

#[async_trait]
impl Capability for Peers {
    const ABOUT: About = About {
        name: "peers",
        wit: include_str!("../../wit/peers.wit"),
    };
    type Call = PeerCall;

    async fn call(&self, turn: &mut Turn<'_>, call: PeerCall) -> Answer {
        let PeerCall::IsInstalled { plugin } = call;
        let mut c = self.host.connection().await?;
        let found = peers::is_installed(&mut c, turn.call, &plugin).await?;
        Ok(Some(Val::Bool(found)))
    }
}
