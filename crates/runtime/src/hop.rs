use std::sync::Arc;

use wash_runtime::engine::ctx::SharedCtx;
use wasmtime::{StoreContextMut, component::Val};

use crate::{
    error::{Error, Resource, Result},
    execute::Target,
    frame::Frame,
    limits::Limits,
    payload::Payload,
    platform,
    recording::{Hop, Recording},
    state::Core,
    values,
};

pub(crate) struct Import {
    pub(crate) interface: Arc<str>,
    pub(crate) function: Arc<str>,
}

pub(crate) trait Crossing: Send {
    type Payload: Payload;

    fn collect(
        self,
        store: &mut StoreContextMut<'_, SharedCtx>,
        limits: &Limits,
    ) -> wasmtime::Result<Result<Self::Payload>>;
}

impl<'a> Crossing for &'a [Val] {
    type Payload = &'a [Val];

    fn collect(
        self,
        _store: &mut StoreContextMut<'_, SharedCtx>,
        limits: &Limits,
    ) -> wasmtime::Result<Result<Self>> {
        Ok(values::check(self, limits).map(|_| self))
    }
}

type Reply<C> = <<C as Crossing>::Payload as Payload>::Reply;

pub(crate) async fn dynamic(
    core: Arc<Core>,
    store: StoreContextMut<'_, SharedCtx>,
    import: Arc<Import>,
    params: &[Val],
    results: &mut [Val],
) -> wasmtime::Result<()> {
    let values = dispatch(core, store, import, params).await?;
    if values.len() != results.len() {
        return Err(wasmtime::format_err!("provider result count differs"));
    }
    results
        .iter_mut()
        .zip(values)
        .for_each(|(slot, value)| *slot = value);
    Ok(())
}

pub(crate) async fn dispatch<C: Crossing>(
    core: Arc<Core>,
    mut store: StoreContextMut<'_, SharedCtx>,
    import: Arc<Import>,
    carried: C,
) -> wasmtime::Result<Reply<C>> {
    let Some(frame) = core.frame(&store.data().active_ctx.store_id) else {
        return Err(wasmtime::format_err!("no invocation context"));
    };
    let request = frame.hop(&import.interface, &import.function);
    let hop = Hop {
        request,
        provider: None,
    };
    let mut recording = Recording::new(core.audit.clone(), frame.chain.deadline, hop);
    match route(&core, &frame, &mut store, &mut recording, carried).await {
        Ok(reply) => {
            recording.finish(Ok(()));
            Ok(reply)
        }
        Err(error) => {
            frame.chain.fail(error.clone());
            recording.finish(Err(error.clone()));
            Err(wasmtime::format_err!("{error}"))
        }
    }
}

async fn route<C: Crossing>(
    core: &Arc<Core>,
    frame: &Frame,
    store: &mut StoreContextMut<'_, SharedCtx>,
    recording: &mut Recording<Hop>,
    carried: C,
) -> Result<Reply<C>> {
    frame.chain.take_hop(core.limits.max_hops)?;
    if platform::holds_transaction(&frame.session).await {
        return Err(Error::TransactionOpen);
    }
    if frame.path.len() >= core.limits.max_call_depth {
        return Err(Error::Budget(Resource::CallDepth));
    }
    let provider = core
        .authorizer
        .authorize(&recording.subject.request)
        .await
        .map_err(|denial| Error::Denied(denial.reason))?;
    recording.subject.provider = Some(provider.clone());
    if frame.path.contains(&provider.plugin) {
        return Err(Error::Incompatible(
            "a plugin cannot be entered twice".into(),
        ));
    }
    let payload = carried
        .collect(store, &core.limits)
        .map_err(|error| Error::Trap(format!("{error:#}")))??;
    let loaded = frame
        .chain
        .generation
        .target(&recording.subject.request, &provider)?;
    let _permit = core.gate.enter_nested(&provider.plugin)?;
    let fuel = store.get_fuel().map_err(unavailable)?;
    let target = Target {
        loaded,
        export: &provider.export,
        function: &recording.subject.request.function,
        limits: &core.limits,
    };
    let child = frame.child(provider.plugin.clone(), provider.digest.clone());
    let (outcome, remaining) = core.run_guest(child, target, payload, fuel).await;
    store.set_fuel(remaining).map_err(unavailable)?;
    recording.fuel_used = fuel.saturating_sub(remaining);
    outcome
}

fn unavailable(error: wasmtime::Error) -> Error {
    Error::Unavailable(error.to_string())
}
