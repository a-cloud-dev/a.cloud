use acloud_core::capabilities::NewJob;
use acloud_runtime::{Fault, Val};
use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Shown, Turn, Wire, calls};
use crate::convert::{field, malformed, optional_text, text};

impl Wire for NewJob {
    fn read(value: &Val) -> Result<Self, Fault> {
        let run_at = match field(value, "run-at")? {
            Val::Option(None) => None,
            Val::Option(Some(found)) => match found.as_ref() {
                Val::S64(micros) => Some(*micros),
                _ => return Err(malformed()),
            },
            _ => return Err(malformed()),
        };
        Ok(NewJob {
            name: text(field(value, "name")?)?.to_owned(),
            input: text(field(value, "input")?)?.to_owned(),
            run_at,
            key: optional_text(field(value, "key")?)?.map(str::to_owned),
        })
    }
}

calls! { pub(crate) enum JobCall {
    "enqueue" => Enqueue { wanted: NewJob },
    "cancel" => Cancel { name: String, key: String },
} }

pub(crate) struct Jobs;

#[async_trait]
impl Capability for Jobs {
    const ABOUT: About = About {
        name: "jobs",
        wit: include_str!("../../wit/jobs.wit"),
    };
    type Call = JobCall;

    async fn call(&self, turn: &mut Turn<'_>, call: JobCall) -> Answer {
        match call {
            JobCall::Enqueue { wanted } => {
                turn.transaction.enqueue(wanted).await?;
                Ok(None)
            }
            JobCall::Cancel { name, key } => {
                Ok(Some(turn.transaction.cancel(&name, &key).await?.show()))
            }
        }
    }
}
