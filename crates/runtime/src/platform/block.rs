use std::sync::{Arc, Weak};

use wash_runtime::engine::ctx::SharedCtx;
use wasmtime::component::{
    ComponentNamedList, ComponentType, Lift, LinkerInstance, Lower, Resource, Val, WasmList,
    types::{ComponentFunc, Type},
};

use super::{
    Fault, FaultKind,
    dispatch::{Carried, Said, answer},
    handles::PlatformHandle,
};
use crate::{hop::Import, state::Core};

#[derive(ComponentType, Lower)]
#[component(variant)]
enum ErrorCase {
    #[component(name = "denied")]
    Denied,
    #[component(name = "not-found")]
    NotFound,
    #[component(name = "invalid")]
    Invalid(String),
    #[component(name = "conflict")]
    Conflict(String),
    #[component(name = "limit")]
    Limit(String),
    #[component(name = "unavailable")]
    Unavailable,
}

impl From<Fault> for ErrorCase {
    fn from(fault: Fault) -> Self {
        match fault.kind {
            FaultKind::Denied => Self::Denied,
            FaultKind::NotFound => Self::NotFound,
            FaultKind::Invalid => Self::Invalid(fault.message),
            FaultKind::Conflict => Self::Conflict(fault.message),
            FaultKind::Limit => Self::Limit(fault.message),
            FaultKind::Unavailable => Self::Unavailable,
        }
    }
}

type Parts = (Vec<Val>, Option<WasmList<u8>>);

trait Arguments: 'static {
    type Lifted: ComponentNamedList + Lift + Send + Sync + 'static;

    fn are(types: &[Type]) -> bool;

    fn parts(lifted: Self::Lifted) -> Parts;
}

fn is_bytes(ty: &Type) -> bool {
    matches!(ty, Type::List(list) if list.ty() == Type::U8)
}

struct HandleAndBytes;

impl Arguments for HandleAndBytes {
    type Lifted = (Resource<PlatformHandle>, WasmList<u8>);

    fn are(types: &[Type]) -> bool {
        matches!(types, [Type::Borrow(_) | Type::Own(_), bytes] if is_bytes(bytes))
    }

    fn parts((handle, bytes): Self::Lifted) -> Parts {
        (vec![Val::U32(handle.rep())], Some(bytes))
    }
}

struct TextAndBytes;

impl Arguments for TextAndBytes {
    type Lifted = (String, WasmList<u8>);

    fn are(types: &[Type]) -> bool {
        matches!(types, [Type::String, bytes] if is_bytes(bytes))
    }

    fn parts((text, bytes): Self::Lifted) -> Parts {
        (vec![Val::String(text)], Some(bytes))
    }
}

struct PersonAndId;

impl Arguments for PersonAndId {
    type Lifted = (Option<String>, String);

    fn are(types: &[Type]) -> bool {
        matches!(types, [Type::Option(person), Type::String] if person.ty() == Type::String)
    }

    fn parts((person, id): Self::Lifted) -> Parts {
        let person = person.map(|name| Box::new(Val::String(name)));
        (vec![Val::Option(person), Val::String(id)], None)
    }
}

struct Range;

impl Arguments for Range {
    type Lifted = (String, u64, u32);

    fn are(types: &[Type]) -> bool {
        matches!(types, [Type::String, Type::U64, Type::U32])
    }

    fn parts((text, from, length): Self::Lifted) -> Parts {
        let args = vec![Val::String(text), Val::U64(from), Val::U32(length)];
        (args, None)
    }
}

struct RangeOfEdition;

impl Arguments for RangeOfEdition {
    type Lifted = (String, String, u64, u32);

    fn are(types: &[Type]) -> bool {
        matches!(types, [Type::String, Type::String, Type::U64, Type::U32])
    }

    fn parts((text, edition, from, length): Self::Lifted) -> Parts {
        let texts = [text, edition].map(Val::String);
        let range = [Val::U64(from), Val::U32(length)];
        (texts.into_iter().chain(range).collect(), None)
    }
}

trait Answered: ComponentType + Lower + Send + Sync + 'static {
    fn of(said: Result<Said, Fault>) -> Self;
}

impl Answered for Result<(), ErrorCase> {
    fn of(said: Result<Said, Fault>) -> Self {
        said.map(drop).map_err(ErrorCase::from)
    }
}

impl Answered for Result<Vec<u8>, ErrorCase> {
    fn of(said: Result<Said, Fault>) -> Self {
        said.map(|said| said.block.unwrap_or_default())
            .map_err(ErrorCase::from)
    }
}

fn bind<A: Arguments, R: Answered>(
    linker: &mut LinkerInstance<'_, SharedCtx>,
    core: &Weak<Core>,
    import: Arc<Import>,
) -> wasmtime::Result<bool>
where
    (R,): ComponentNamedList + Lower + 'static,
{
    let core = core.clone();
    let name = import.function.clone();
    linker.func_wrap_async(&name, move |store, lifted: A::Lifted| {
        let core = core.clone();
        let import = import.clone();
        Box::new(async move {
            let core = core
                .upgrade()
                .ok_or_else(|| wasmtime::format_err!("runtime is gone"))?;
            let (params, block) = A::parts(lifted);
            let carried = Carried {
                params: &params,
                block: block.as_ref(),
            };
            let said = answer(core, store, import, carried).await?;
            Ok((R::of(said),))
        })
    })?;
    Ok(true)
}

fn bind_answer<A: Arguments>(
    linker: &mut LinkerInstance<'_, SharedCtx>,
    core: &Weak<Core>,
    import: Arc<Import>,
    result: &Type,
) -> wasmtime::Result<bool> {
    let Type::Result(result) = result else {
        return Ok(false);
    };
    match result.ok() {
        None => bind::<A, Result<(), ErrorCase>>(linker, core, import),
        Some(ok) if is_bytes(&ok) => bind::<A, Result<Vec<u8>, ErrorCase>>(linker, core, import),
        Some(_) => Ok(false),
    }
}

fn carries_bytes(params: &[Type], results: &[Type]) -> bool {
    let answers = results.iter().any(|result| {
        matches!(result, Type::Result(found) if found.ok().is_some_and(|ok| is_bytes(&ok)))
    });
    answers || params.iter().any(is_bytes)
}

pub(crate) fn link(
    linker: &mut LinkerInstance<'_, SharedCtx>,
    core: &Weak<Core>,
    import: Arc<Import>,
    func: &ComponentFunc,
) -> wasmtime::Result<bool> {
    let params: Vec<Type> = func.params().map(|(_, ty)| ty).collect();
    let results: Vec<Type> = func.results().collect();
    let [result] = results.as_slice() else {
        return Ok(false);
    };
    if !carries_bytes(&params, &results) {
        return Ok(false);
    }
    if HandleAndBytes::are(&params) {
        bind_answer::<HandleAndBytes>(linker, core, import, result)
    } else if TextAndBytes::are(&params) {
        bind_answer::<TextAndBytes>(linker, core, import, result)
    } else if PersonAndId::are(&params) {
        bind_answer::<PersonAndId>(linker, core, import, result)
    } else if Range::are(&params) {
        bind_answer::<Range>(linker, core, import, result)
    } else if RangeOfEdition::are(&params) {
        bind_answer::<RangeOfEdition>(linker, core, import, result)
    } else {
        Ok(false)
    }
}
