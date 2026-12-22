use std::sync::Arc;

use wash_runtime::engine::ctx::SharedCtx;
use wasmtime::{StoreContextMut, component::Val};

use crate::{
    error::{Error, Resource, Result},
    execute::Target,
    frame::Frame,
    platform,
    recording::{Hop, Recording},
    state::Core,
    values,
};

pub(crate) struct Import {
    pub(crate) interface: Arc<str>,
    pub(crate) function: Arc<str>,
}

pub(crate) async fn dispatch(
    core: Arc<Core>,
    mut store: StoreContextMut<'_, SharedCtx>,
    import: Arc<Import>,
    params: &[Val],
    results: &mut [Val],
) -> wasmtime::Result<()> {
    let Some(frame) = core.frame(&store.data().active_ctx.store_id) else {
        return Err(wasmtime::format_err!("no invocation context"));
    };
    let request = frame.hop(&import.interface, &import.function);
    let hop = Hop {
        request,
        provider: None,
    };
    let mut recording = Recording::new(core.audit.clone(), frame.chain.deadline, hop);
    let outcome = route(&core, &frame, &mut store, &mut recording, params).await;
    match outcome {
        Ok(values) if values.len() == results.len() => {
            results
                .iter_mut()
                .zip(values)
                .for_each(|(slot, value)| *slot = value);
            recording.finish(Ok(()));
            Ok(())
        }
        Ok(_) => Err(refuse(
            &frame,
            recording,
            Error::Incompatible("provider result count differs".into()),
        )),
        Err(error) => Err(refuse(&frame, recording, error)),
    }
}

fn refuse(frame: &Frame, recording: Recording<Hop>, error: Error) -> wasmtime::Error {
    frame.chain.fail(error.clone());
    recording.finish(Err(error.clone()));
    wasmtime::format_err!("{error}")
}

async fn route(
    core: &Arc<Core>,
    frame: &Frame,
    store: &mut StoreContextMut<'_, SharedCtx>,
    recording: &mut Recording<Hop>,
    params: &[Val],
) -> Result<Vec<Val>> {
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
    values::check(params, &core.limits)?;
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
    };
    let child = frame.child(provider.plugin.clone(), provider.digest.clone());
    let (outcome, remaining) = core.execute(child, target, params, fuel).await;
    store.set_fuel(remaining).map_err(unavailable)?;
    recording.fuel_used = fuel.saturating_sub(remaining);
    let values = outcome?;
    values::check(&values, &core.limits)?;
    Ok(values)
}

fn unavailable(error: wasmtime::Error) -> Error {
    Error::Unavailable(error.to_string())
}
