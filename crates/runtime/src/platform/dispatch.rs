use std::sync::Arc;

use tokio::time::Instant;
use wash_runtime::engine::ctx::SharedCtx;
use wasmtime::{
    AsContext, StoreContextMut,
    component::{Val, WasmList},
};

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

#[derive(Default)]
pub(super) struct Said {
    pub(super) value: Option<Val>,
    pub(super) block: Option<Vec<u8>>,
}

pub(super) struct Carried<'a> {
    pub(super) params: &'a [Val],
    pub(super) block: Option<&'a WasmList<u8>>,
}

pub(crate) async fn dispatch(
    core: Arc<Core>,
    store: StoreContextMut<'_, SharedCtx>,
    import: Arc<Import>,
    params: &[Val],
    results: &mut [Val],
) -> wasmtime::Result<()> {
    let [result] = results else {
        return Err(wasmtime::format_err!("platform functions have one result"));
    };
    let carried = Carried {
        params,
        block: None,
    };
    *result = match answer(core, store, import, carried).await? {
        Ok(said) => Val::Result(Ok(said.value.map(Box::new))),
        Err(fault) => fault.encode(),
    };
    Ok(())
}

pub(super) async fn answer(
    core: Arc<Core>,
    mut store: StoreContextMut<'_, SharedCtx>,
    import: Arc<Import>,
    carried: Carried<'_>,
) -> wasmtime::Result<std::result::Result<Said, Fault>> {
    let id = &store.data().active_ctx.store_id;
    let Some(frame) = core.frame(id) else {
        let fault = core.missing_frame(id);
        return fault
            .map(Err)
            .ok_or_else(|| wasmtime::format_err!("no invocation context"));
    };
    let hop = Hop {
        request: frame.hop(&import.interface, &import.function),
        provider: None,
    };
    let mut recording = Recording::new(core.audit.clone(), frame.chain.deadline, hop);
    let outcome = serve(&core, &frame, &mut store, &mut recording, carried).await;
    match outcome {
        Ok(said) => {
            recording.finish(Ok(()));
            Ok(Ok(said))
        }
        Err(Stop::Fault(fault)) => {
            recording.finish(Err(Error::Refused(fault.kind)));
            Ok(Err(fault))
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
    carried: Carried<'_>,
) -> std::result::Result<Said, Stop> {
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
    let params = handles::lower(store, carried.params).map_err(trapped)?;
    let length = carried.block.map(WasmList::len);
    let bytes =
        values::check_block(&params, length, &core.limits).map_err(|_| too_large("arguments"))?;
    spend(store, recording, bytes as u64)?;
    let block = carried
        .block
        .map(|list| list.as_le_slice(store.as_context()).to_vec());
    let given = (&params[..], block.as_deref());
    let said = call(core, frame, provider, recording, given).await?;
    let block = said.block.as_ref().map(Vec::len);
    let bytes = values::check_block(said.value.as_slice(), block, &core.limits)
        .map_err(|_| too_large("result"))?;
    spend(store, recording, bytes as u64)?;
    let function = &recording.subject.request.function;
    match said.value {
        Some(value) if answers_handle(provider, &interface, function) => Ok(Said {
            value: Some(handles::lift(store, value).map_err(trapped)?),
            block: None,
        }),
        value => Ok(Said { value, ..said }),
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
    (args, block): (&[Val], Option<&[u8]>),
) -> std::result::Result<Said, Stop> {
    let request = &recording.subject.request;
    let mut slot = frame.session.lock().await;
    let session = slot.get_or_insert_with(|| provider.session(&invocation_of(frame, request)));
    let deadline = frame.chain.deadline;
    let platform = PlatformRequest {
        interface: &request.interface,
        function: &request.function,
        args,
        block,
        remaining: deadline.saturating_duration_since(Instant::now()),
        max_bytes: core.limits.max_value_bytes,
    };
    let outcome = tokio::time::timeout_at(deadline, session.call(platform))
        .await
        .map_err(|_| Error::Deadline)?;
    Ok(Said {
        value: outcome?,
        block: session.take_block(),
    })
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
