use acloud_core::capabilities::{Level, LogLine};
use acloud_runtime::{Fault, Val};
use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Turn, Wire, calls};
use crate::convert::{list, malformed, text};

impl Wire for Level {
    fn read(value: &Val) -> Result<Self, Fault> {
        let Val::Enum(name) = value else {
            return Err(malformed());
        };
        match name.as_str() {
            "debug" => Ok(Level::Debug),
            "info" => Ok(Level::Info),
            "warn" => Ok(Level::Warn),
            "error" => Ok(Level::Error),
            _ => Err(malformed()),
        }
    }
}

fn pair(value: &Val) -> Result<(String, String), Fault> {
    let Val::Tuple(pair) = value else {
        return Err(malformed());
    };
    match pair.as_slice() {
        [key, value] => Ok((text(key)?.to_owned(), text(value)?.to_owned())),
        _ => Err(malformed()),
    }
}

pub(crate) struct Fields(Vec<(String, String)>);

impl Wire for Fields {
    fn read(value: &Val) -> Result<Self, Fault> {
        list(value)?
            .iter()
            .map(pair)
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

calls! { pub(crate) enum LogCall {
    reading "write" => Write { severity: Level, message: String, fields: Fields },
} }

pub(crate) struct Log;

#[async_trait]
impl Capability for Log {
    const ABOUT: About = About {
        name: "log",
        wit: include_str!("../../wit/log.wit"),
    };
    type Call = LogCall;

    async fn call(&self, turn: &mut Turn<'_>, call: LogCall) -> Answer {
        let LogCall::Write {
            severity,
            message,
            fields,
        } = call;
        LogLine::new(&message, &fields.0).write(turn.call, severity);
        Ok(None)
    }
}
