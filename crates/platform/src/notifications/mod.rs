use std::collections::BTreeMap;

use acloud_core::capabilities::Notice;
use acloud_runtime::{Fault, Val};
use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Shown, Turn, Wire, calls};
use crate::convert::{field, list, malformed, optional_text, subjects, text};

fn arguments(value: &Val) -> Result<BTreeMap<String, String>, Fault> {
    list(value)?
        .iter()
        .map(|pair| match pair {
            Val::Tuple(parts) => match parts.as_slice() {
                [name, value] => Ok((text(name)?.to_owned(), text(value)?.to_owned())),
                _ => Err(malformed()),
            },
            _ => Err(malformed()),
        })
        .collect()
}

impl Wire for Notice {
    fn read(value: &Val) -> Result<Self, Fault> {
        Ok(Self {
            kind: text(field(value, "kind")?)?.to_owned(),
            about: subjects(field(value, "about")?)?,
            path: text(field(value, "path")?)?.to_owned(),
            arguments: arguments(field(value, "arguments")?)?,
            key: optional_text(field(value, "key")?)?.map(str::to_owned),
        })
    }
}

calls! { pub(crate) enum NotificationCall {
    "send" => Send { recipients: Vec<String>, wanted: Notice },
    "withdraw" => Withdraw { about: (String, String) },
} }

pub(crate) struct Notifications;

#[async_trait]
impl Capability for Notifications {
    const ABOUT: About = About {
        name: "notifications",
        wit: include_str!("../../wit/notifications.wit"),
    };
    type Call = NotificationCall;

    async fn call(&self, turn: &mut Turn<'_>, call: NotificationCall) -> Answer {
        match call {
            NotificationCall::Send { recipients, wanted } => {
                let told = turn.transaction.notify(&recipients, &wanted).await?;
                Ok(Some(told.show()))
            }
            NotificationCall::Withdraw { about: (kind, id) } => {
                turn.transaction.withdraw(&kind, &id).await?;
                Ok(None)
            }
        }
    }
}
