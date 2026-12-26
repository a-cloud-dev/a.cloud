use std::sync::Arc;

use tokio::time::Instant;
use wash_runtime::engine::ctx::SharedCtx;
use wasmtime::{StoreContextMut, component::Val};

use super::{Fault, FaultKind, Invocation, PlatformProvider, PlatformRequest, handles};
use crate::{
    auth::HopRequest,
    error::{Error, Resource, Result},
    frame::Frame,
    hop::Import,
    recording::{Hop, Recording},
    state::Core,
    values,
};

enum Stop {
    Fault(Fault),
    Trap(Error),
}

impl From<Fault> for Stop {
    fn from(fault: Fault) -> Self {
        Self::Fault(fault)
    }
}

impl From<Error> for Stop {
    fn from(error: Error) -> Self {
        Self::Trap(error)
    }
}

pub(crate) async fn dispatch(
    core: Arc<Core>,
    mut store: StoreContextMut<'_, SharedCtx>,
    import: Arc<Import>,
    params: &[Val],
    results: &mut [Val],
) -> wasmtime::Result<()> {
    let [result] = results else {
        return Err(wasmtime::format_err!("platform functions have one result"));
    };
    let id = &store.data().active_ctx.store_id;
    let Some(frame) = core.frame(id) else {
        let fault = core.missing_frame(id);
        *result = fault
            .ok_or_else(|| wasmtime::format_err!("no invocation context"))?
            .encode();
        return Ok(());
    };
    let hop = Hop {
        request: frame.hop(&import.interface, &import.function),
        provider: None,
    };
    let mut recording = Recording::new(core.audit.clone(), frame.chain.deadline, hop);
    let outcome = serve(&core, &frame, &mut store, &mut recording, params).await;
    match outcome {
        Ok(value) => {
            *result = Val::Result(Ok(value.map(Box::new)));
            recording.finish(Ok(()));
            Ok(())
        }
        Err(Stop::Fault(fault)) => {
            *result = fault.encode();
            recording.finish(Err(Error::Refused(fault.kind)));
            Ok(())
        }
        Err(Stop::Trap(error)) => {
            frame.chain.fail(error.clone());
            recording.finish(Err(error.clone()));
            Err(wasmtime::format_err!("{error}"))
        }
    }
}

async fn serve(
    core: &Core,
    frame: &Frame,
    store: &mut StoreContextMut<'_, SharedCtx>,
    recording: &mut Recording<Hop>,
    params: &[Val],
) -> std::result::Result<Option<Val>, Stop> {
    frame
        .chain
        .take_platform_call(core.limits.max_platform_calls)?;
    spend(store, recording, core.limits.platform_call_fuel)?;
    let provider = core
        .platform
        .as_deref()
        .ok_or_else(|| Error::Unavailable("no platform provider".into()))?;
    let invocation = Invocation::from(&recording.subject.request);
    let interface = recording.subject.request.interface.clone();
    provider.authorize(&invocation, &interface).await?;
    let params = handles::lower(store, params).map_err(trapped)?;
    let bytes = values::check(&params, &core.limits).map_err(|_| too_large("arguments"))?;
    spend(store, recording, bytes as u64)?;
    let value = call(core, frame, provider, recording, &params).await?;
    let bytes = values::check(value.as_slice(), &core.limits).map_err(|_| too_large("result"))?;
    spend(store, recording, bytes as u64)?;
    let function = &recording.subject.request.function;
    match value {
        Some(value) if answers_handle(provider, &interface, function) => {
            Ok(Some(handles::lift(store, value).map_err(trapped)?))
        }
        value => Ok(value),
    }
}

fn answers_handle(provider: &dyn PlatformProvider, interface: &str, function: &str) -> bool {
    provider
        .interfaces()
        .iter()
        .any(|found| found.name() == interface && found.answers_handle(function))
}

fn trapped(error: wasmtime::Error) -> Error {
    Error::Trap(format!("{error:#}"))
}

fn invocation_of(frame: &Frame, request: &HopRequest) -> Invocation {
    let invocation = Invocation::from(request);
    if frame.path.len() > 1 {
        return invocation;
    }
    Invocation {
        files: frame.chain.files.clone(),
        ..invocation
    }
}

async fn call(
    core: &Core,
    frame: &Frame,
    provider: &dyn PlatformProvider,
    recording: &Recording<Hop>,
    params: &[Val],
) -> std::result::Result<Option<Val>, Stop> {
    let request = &recording.subject.request;
    let mut slot = frame.session.lock().await;
    let session = slot.get_or_insert_with(|| provider.session(&invocation_of(frame, request)));
    let deadline = frame.chain.deadline;
    let platform = PlatformRequest {
        interface: &request.interface,
        function: &request.function,
        args: params,
        remaining: deadline.saturating_duration_since(Instant::now()),
        max_bytes: core.limits.max_value_bytes,
    };
    let outcome = tokio::time::timeout_at(deadline, session.call(platform))
        .await
        .map_err(|_| Error::Deadline)?;
    Ok(outcome?)
}

fn too_large(what: &str) -> Fault {
    Fault::new(FaultKind::Limit, format!("{what} exceed the value limit"))
}

fn spend(
    store: &mut StoreContextMut<'_, SharedCtx>,
    recording: &mut Recording<Hop>,
    fuel: u64,
) -> Result<()> {
    let unavailable = |error: wasmtime::Error| Error::Unavailable(error.to_string());
    let left = store.get_fuel().map_err(unavailable)?;
    let remaining = left
        .checked_sub(fuel)
        .ok_or(Error::Budget(Resource::Fuel))?;
    store.set_fuel(remaining).map_err(unavailable)?;
    recording.fuel_used = recording.fuel_used.saturating_add(fuel);
    Ok(())
}
