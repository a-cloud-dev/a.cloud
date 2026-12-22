use std::borrow::Cow;

use wash_runtime::engine::ctx::SharedCtx;
use wasmtime::{
    StoreContextMut,
    component::{Resource, ResourceType, Val},
};

pub(crate) struct PlatformHandle;

pub(crate) fn resource_type() -> ResourceType {
    ResourceType::host::<PlatformHandle>()
}

pub(super) fn lower<'a>(
    store: &mut StoreContextMut<'_, SharedCtx>,
    params: &'a [Val],
) -> wasmtime::Result<Cow<'a, [Val]>> {
    if !params.iter().any(|param| matches!(param, Val::Resource(_))) {
        return Ok(Cow::Borrowed(params));
    }
    params
        .iter()
        .map(|param| match param {
            Val::Resource(handle) => {
                let handle: Resource<PlatformHandle> = handle.try_into_resource(&mut *store)?;
                Ok(Val::U32(handle.rep()))
            }
            other => Ok(other.clone()),
        })
        .collect::<wasmtime::Result<Vec<_>>>()
        .map(Cow::Owned)
}

pub(super) fn lift(
    store: &mut StoreContextMut<'_, SharedCtx>,
    value: Val,
) -> wasmtime::Result<Val> {
    let Val::U32(number) = value else {
        return Err(wasmtime::format_err!(
            "the platform answered without a handle"
        ));
    };
    let handle = Resource::<PlatformHandle>::new_own(number);
    Ok(Val::Resource(handle.try_into_resource_any(store)?))
}
