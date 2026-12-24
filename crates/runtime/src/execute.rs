use std::sync::Arc;

use wash_runtime::engine::{ctx::SharedCtx, guest_memory::GuestMemoryBudget};
use wasmtime::{Store, Trap, component::Val};
use wasmtime_wasi::WasiCtxBuilder;

use crate::{
    error::{Error, Resource, Result},
    frame::Frame,
    limits::Limits,
    memory::{self, MemoryRefusal},
    payload::{Entry, Payload},
    platform,
    pool::Loaded,
    state::Core,
    warm::Guest,
};

const EPOCH_TICKS_PER_CALL: u64 = 10;

pub(crate) struct Target<'a> {
    pub(crate) loaded: &'a Loaded,
    pub(crate) export: &'a str,
    pub(crate) function: &'a str,
    pub(crate) limits: &'a Limits,
}

impl Core {
    pub(crate) async fn execute(
        self: &Arc<Self>,
        frame: Frame,
        target: Target<'_>,
        args: &[Val],
        fuel: u64,
    ) -> (Result<Vec<Val>>, u64) {
        self.run_guest(frame, target, args, fuel).await
    }

    pub(crate) async fn run_guest<P: Payload>(
        self: &Arc<Self>,
        frame: Frame,
        target: Target<'_>,
        payload: P,
        fuel: u64,
    ) -> (Result<P::Reply>, u64) {
        let chain = frame.chain.clone();
        let is_provider = frame.path.len() > 1;
        let warm = is_provider
            .then(|| chain.warm.take(&frame.path, &frame.digest))
            .flatten();
        let guest = match warm {
            Some(guest) => refuel(guest, self, fuel),
            None => {
                chain
                    .warm
                    .make_room(frame.path.len(), self.limits.max_call_depth);
                self.fresh_guest(target.loaded, fuel).await
            }
        };
        let mut guest = match guest {
            Ok(guest) => guest,
            Err(error) => return (Err(error), fuel),
        };
        let parking = is_provider.then(|| (frame.path.clone(), frame.digest.clone()));
        let store_id = guest.store.data().active_ctx.store_id.clone();
        let session = frame.session.clone();
        let registered = self.register(store_id, frame);
        let outcome = self.call(&mut guest, &target, payload).await;
        platform::close(&session).await;
        let remaining = guest.store.get_fuel().unwrap_or(0);
        drop(registered);
        let outcome = outcome.unwrap_or_else(|error| {
            Err(chain
                .failure()
                .unwrap_or_else(|| classify(&error, guest.memory.happened())))
        });
        if let (Ok(_), Some((path, digest))) = (&outcome, parking) {
            chain.warm.park(path, digest, guest);
        }
        (outcome, remaining)
    }

    async fn call<P: Payload>(
        &self,
        guest: &mut Guest,
        target: &Target<'_>,
        payload: P,
    ) -> wasmtime::Result<Result<P::Reply>> {
        let (index, results) = target.loaded.export(target.export, target.function)?;
        let instance = match guest.instance {
            Some(instance) => instance,
            None => target.loaded.instantiate(&mut guest.store).await?,
        };
        guest.instance = Some(instance);
        let entry = Entry { index, results };
        payload
            .call(&mut guest.store, instance, entry, target.limits)
            .await
    }

    pub(crate) async fn fresh_guest(&self, loaded: &Loaded, fuel: u64) -> Result<Guest> {
        self.guest_within(loaded, fuel, None).await
    }

    pub(crate) async fn guest_within(
        &self,
        loaded: &Loaded,
        fuel: u64,
        group: Option<&Arc<GuestMemoryBudget>>,
    ) -> Result<Guest> {
        let (store, memory) = self.fresh_store(loaded, fuel, group).await?;
        Ok(Guest {
            store,
            instance: None,
            memory,
        })
    }

    async fn fresh_store(
        &self,
        loaded: &Loaded,
        fuel: u64,
        group: Option<&Arc<GuestMemoryBudget>>,
    ) -> Result<(Store<SharedCtx>, MemoryRefusal)> {
        let mut store = loaded.new_store().await?;
        let memory = memory::limit(&mut store, self.limits.max_store_memory_bytes, group)?;
        let data = store.data_mut();
        data.active_ctx.ctx = WasiCtxBuilder::new().build();
        data.table
            .set_max_capacity(self.limits.max_host_resources.saturating_add(1));
        store
            .set_fuel(fuel)
            .and_then(|()| store.fuel_async_yield_interval(Some(self.limits.fuel_yield_interval)))
            .map_err(unavailable)?;
        Ok((store, memory))
    }
}

fn refuel(mut guest: Guest, core: &Core, fuel: u64) -> Result<Guest> {
    guest.memory.reset();
    guest.store.set_epoch_deadline(EPOCH_TICKS_PER_CALL);
    guest
        .store
        .set_fuel(fuel)
        .and_then(|()| {
            guest
                .store
                .fuel_async_yield_interval(Some(core.limits.fuel_yield_interval))
        })
        .map_err(unavailable)?;
    Ok(guest)
}

fn unavailable(error: wasmtime::Error) -> Error {
    Error::Unavailable(error.to_string())
}

pub(crate) fn classify(error: &wasmtime::Error, memory_refused: bool) -> Error {
    if matches!(error.downcast_ref::<Trap>(), Some(Trap::OutOfFuel)) {
        Error::Budget(Resource::Fuel)
    } else if memory_refused {
        Error::Budget(Resource::Memory)
    } else {
        Error::Trap(format!("{error:#}"))
    }
}
