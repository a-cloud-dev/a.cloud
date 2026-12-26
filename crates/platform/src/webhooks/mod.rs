use acloud_core::capabilities as core;
use acloud_runtime::Val;
use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Turn, calls};
use crate::convert::record;

calls! { pub(crate) enum WebhookCall {
    "open" => Open { name: String, about: String },
    "set-secret" => SetSecret { name: String, about: String, secret: String },
    "close" => Close { name: String, about: String },
} }

pub(crate) struct Webhooks {
    pub(crate) webhooks: core::Webhooks,
}

#[async_trait]
impl Capability for Webhooks {
    const ABOUT: About = About {
        name: "webhooks",
        wit: include_str!("../../wit/webhooks.wit"),
    };
    type Call = WebhookCall;

    async fn call(&self, turn: &mut Turn<'_>, call: WebhookCall) -> Answer {
        let by = turn.call;
        match call {
            WebhookCall::Open { name, about } => {
                let hook = self.webhooks.open(by, &name, &about).await?;
                Ok(Some(record(vec![
                    ("url", Val::String(hook.url)),
                    ("secret", Val::String(hook.secret)),
                ])))
            }
            WebhookCall::SetSecret {
                name,
                about,
                secret,
            } => {
                self.webhooks.set_secret(by, &name, &about, &secret).await?;
                Ok(None)
            }
            WebhookCall::Close { name, about } => {
                self.webhooks.close(by, &name, &about).await?;
                Ok(None)
            }
        }
    }
}
