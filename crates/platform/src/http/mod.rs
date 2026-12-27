mod held;
mod outbound;
mod request;
mod respond;
mod send;
mod servers;

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::{CallBlobs, Host};
use acloud_rights::{Call as Invocation, Error as CapabilityError};
use acloud_runtime::Fault;
use async_trait::async_trait;

pub use outbound::Outbound;

use crate::capability::{About, Answer, Call, Capability, Rest, Turn};
use crate::convert::malformed;

const MAX_CALLS_PER_INVOCATION: u32 = 32;
const WINDOW: Duration = Duration::from_secs(60);

type Windows = HashMap<(String, String), (Instant, u32)>;

pub(crate) struct Gateway {
    host: Host,
    outbound: Outbound,
    windows: Mutex<Windows>,
    servers: servers::Servers,
    held: held::Held,
}

impl Gateway {
    pub(crate) fn new(host: Host, outbound: Outbound) -> Result<Self, reqwest::Error> {
        outbound.client()?;
        Ok(Self {
            host,
            outbound,
            windows: Mutex::default(),
            servers: servers::Servers::default(),
            held: held::Held::default(),
        })
    }

    fn admit(&self, invocation: &Invocation, used: &mut u32) -> Result<(), CapabilityError> {
        *used += 1;
        if *used > MAX_CALLS_PER_INVOCATION {
            return Err(CapabilityError::Limit(
                "32 requests in one call at most".into(),
            ));
        }
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        windows.retain(|_, (since, _)| since.elapsed() < WINDOW);
        let key = (invocation.tenant.clone(), invocation.plugin.clone());
        let (_, count) = windows.entry(key).or_insert((Instant::now(), 0));
        if *count >= self.outbound.calls_per_minute {
            return Err(CapabilityError::Limit(
                "too many requests in a minute".into(),
            ));
        }
        *count += 1;
        Ok(())
    }
}

pub(crate) struct Exchange<'a> {
    pub(crate) capabilities: &'a Host,
    pub(crate) invocation: &'a Invocation,
    pub(crate) blobs: &'a mut CallBlobs,
    pub(crate) used: &'a mut u32,
}

pub(crate) struct Send(request::Request);

impl Call for Send {
    fn read(function: &str, rest: Rest<'_>) -> Result<Self, Fault> {
        let ("send", Some(wanted)) = (function, rest.only()) else {
            return Err(malformed());
        };
        request::Request::parse(wanted).map(Self)
    }

    fn is_reading(&self) -> bool {
        self.0.method == reqwest::Method::GET
    }

    fn fits_a_transaction(&self) -> bool {
        false
    }
}

#[async_trait]
impl Capability for Gateway {
    const ABOUT: About = About {
        name: "http-client",
        wit: include_str!("../../wit/http-client.wit"),
    };
    type Call = Send;

    async fn call(&self, turn: &mut Turn<'_>, Send(request): Send) -> Answer {
        let exchange = Exchange {
            capabilities: &self.host,
            invocation: turn.call,
            blobs: turn.blobs.of_call(),
            used: turn.requests,
        };
        self.send(exchange, request).await.map(Some)
    }
}
