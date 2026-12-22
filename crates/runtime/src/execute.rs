use std::sync::Arc;

use wash_runtime::engine::ctx::SharedCtx;
use wasmtime::{Store, Trap, component::Val};
use wasmtime_wasi::WasiCtxBuilder;

use crate::{
    error::{Error, Resource, Result},
    frame::Frame,
    memory::{self, MemoryRefusal},
    platform,
    pool::Loaded,
    state::Core,
};

pub(crate) struct Target<'a> {
    pub(crate) loaded: &'a Loaded,
    pub(crate) export: &'a str,
    pub(crate) function: &'a str,
}

impl Core {
    pub(crate) async fn execute(
        self: &Arc<Self>,
        frame: Frame,
        target: Target<'_>,
        args: &[Val],
        fuel: u64,
    ) -> (Result<Vec<Val>>, u64) {
        let chain = frame.chain.clone();
        let (mut store, memory) = match self.fresh_store(target.loaded, fuel).await {
            Ok(store) => store,
            Err(error) => return (Err(error), fuel),
        };
        let store_id = store.data().active_ctx.store_id.clone();
        let session = frame.session.clone();
        let registered = self.register(store_id, frame);
        let outcome = call(&mut store, &target, args).await;
        platform::close(&session).await;
        let remaining = store.get_fuel().unwrap_or(0);
        drop(store);
        drop(registered);
        let outcome = outcome.map_err(|error| {
            chain
                .failure()
                .unwrap_or_else(|| classify(&error, memory.happened()))
        });
        (outcome, remaining)
    }

    async fn fresh_store(
        &self,
        loaded: &Loaded,
        fuel: u64,
    ) -> Result<(Store<SharedCtx>, MemoryRefusal)> {
        let mut store = loaded.new_store().await?;
        let memory = memory::limit(&mut store, self.limits.max_store_memory_bytes)?;
        let data = store.data_mut();
        data.active_ctx.ctx = WasiCtxBuilder::new().build();
        data.table
            .set_max_capacity(self.limits.max_host_resources.saturating_add(1));
        store
            .set_fuel(fuel)
            .and_then(|()| store.fuel_async_yield_interval(Some(self.limits.fuel_yield_interval)))
            .map_err(|error| Error::Unavailable(error.to_string()))?;
        Ok((store, memory))
    }
}

async fn call(
    store: &mut Store<SharedCtx>,
    target: &Target<'_>,
    args: &[Val],
) -> wasmtime::Result<Vec<Val>> {
    let (index, results) = target.loaded.export(target.export, target.function)?;
    let instance = target.loaded.instantiate(&mut *store).await?;
    let func = instance
        .get_func(&mut *store, index)
        .ok_or_else(|| wasmtime::format_err!("export is not a function"))?;
    let mut values = vec![Val::Bool(false); results];
    func.call_async(&mut *store, args, &mut values).await?;
    Ok(values)
}

fn classify(error: &wasmtime::Error, memory_refused: bool) -> Error {
    if matches!(error.downcast_ref::<Trap>(), Some(Trap::OutOfFuel)) {
        Error::Budget(Resource::Fuel)
    } else if memory_refused {
        Error::Budget(Resource::Memory)
    } else {
        Error::Trap(format!("{error:#}"))
    }
}
