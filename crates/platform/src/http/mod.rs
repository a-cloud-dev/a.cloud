mod held;
mod outbound;
mod request;
mod respond;
mod send;
mod servers;

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use acloud_core::capabilities::{CallBlobs, Capabilities, CapabilityError, Invocation};
use acloud_runtime::{Fault, Val};
use async_trait::async_trait;

pub use outbound::{Lookup, Outbound};

use crate::capability::{About, Answer, Call, Capability, Turn};
use crate::convert::malformed;

const MAX_CALLS_PER_INVOCATION: u32 = 32;
const WINDOW: Duration = Duration::from_secs(60);

type Windows = HashMap<(String, String), (Instant, u32)>;

pub(crate) struct Gateway {
    host: Capabilities,
    outbound: Outbound,
    windows: Mutex<Windows>,
    servers: servers::Servers,
    held: held::Held,
}

impl Gateway {
    pub(crate) fn new(host: Capabilities, outbound: Outbound) -> Result<Self, reqwest::Error> {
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
    pub(crate) capabilities: &'a Capabilities,
    pub(crate) invocation: &'a Invocation,
    pub(crate) blobs: &'a mut CallBlobs,
    pub(crate) used: &'a mut u32,
}

pub(crate) struct Send(request::Request);

impl Call for Send {
    fn read(function: &str, args: &[Val]) -> Result<Self, Fault> {
        let ("send", [wanted]) = (function, args) else {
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
