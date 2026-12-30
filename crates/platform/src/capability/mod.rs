mod wire;

use std::sync::Arc;

use crate::PlatformTransaction;
use acloud_rights::identity::Actor;
use acloud_rights::{Call as Invocation, Error, Result as CapabilityResult};
use acloud_runtime::{Fault, FaultKind, Press, Val};
use async_trait::async_trait;

use crate::blobs::wire::OpenBlobs;
use crate::fault;

pub(crate) use wire::{Rest, Shown, Wire, calls, is_reading_word};

pub(crate) struct About {
    pub(crate) name: &'static str,
    pub(crate) wit: &'static str,
}

pub(crate) trait Call: Sized + Send {
    fn read(function: &str, rest: Rest<'_>) -> Result<Self, Fault>;

    fn is_reading(&self) -> bool;

    fn fits_a_transaction(&self) -> bool {
        true
    }
}

pub(crate) type Answer = CapabilityResult<Option<Val>>;

pub(crate) struct Turn<'a> {
    pub(crate) call: &'a Invocation,
    pub(crate) caller: Option<&'a str>,
    pub(crate) is_guest: bool,
    pub(crate) by_hand: Option<&'a Press>,
    pub(crate) zone: &'a str,
    pub(crate) transaction: &'a mut PlatformTransaction,
    pub(crate) blobs: &'a mut OpenBlobs,
    pub(crate) requests: &'a mut u32,
    pub(crate) answered: &'a mut Option<Vec<u8>>,
    pub(crate) named: &'a mut Option<Actor>,
}

impl Turn<'_> {
    pub(crate) const fn refuse_guests(&self) -> CapabilityResult<()> {
        if self.is_guest {
            return Err(Error::Denied);
        }
        Ok(())
    }
}

#[async_trait]
pub(crate) trait Capability: Send + Sync {
    const ABOUT: About;
    type Call: Call;

    async fn call(&self, turn: &mut Turn<'_>, call: Self::Call) -> Answer;
}

#[async_trait]
pub(crate) trait Routed: Send + Sync {
    fn about(&self) -> &'static About;

    async fn run(
        &self,
        turn: &mut Turn<'_>,
        is_read_only: bool,
        function: &str,
        rest: Rest<'_>,
    ) -> Result<Option<Val>, Fault>;
}

#[async_trait]
impl<C: Capability> Routed for C {
    fn about(&self) -> &'static About {
        &C::ABOUT
    }

    async fn run(
        &self,
        turn: &mut Turn<'_>,
        is_read_only: bool,
        function: &str,
        rest: Rest<'_>,
    ) -> Result<Option<Val>, Fault> {
        let call = <C::Call as Call>::read(function, rest)?;
        if is_read_only && !call.is_reading() {
            return Err(Fault::new(FaultKind::Denied, ""));
        }
        if turn.transaction.is_open() && !call.fits_a_transaction() {
            return Err(Fault::new(FaultKind::Invalid, "not inside a transaction"));
        }
        self.call(turn, call).await.map_err(fault)
    }
}

pub(crate) type Routes = Arc<[Box<dyn Routed>]>;
