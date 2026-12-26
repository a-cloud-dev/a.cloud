pub(crate) mod told;

use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Turn, calls};

calls! { pub(crate) enum EventCall {
    "publish" => Publish { name: String, subject: (String, String) },
} }

pub(crate) struct Events;

#[async_trait]
impl Capability for Events {
    const ABOUT: About = About {
        name: "events",
        wit: include_str!("../../wit/events.wit"),
    };
    type Call = EventCall;

    async fn call(&self, turn: &mut Turn<'_>, call: EventCall) -> Answer {
        let EventCall::Publish { name, subject } = call;
        let (kind, id) = subject;
        turn.transaction.publish(&name, &kind, &id).await?;
        Ok(None)
    }
}
