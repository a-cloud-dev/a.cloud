use std::{
    marker::PhantomData,
    sync::{Arc, Weak},
};

use wash_runtime::engine::ctx::SharedCtx;
use wasmtime::{
    AsContext, Store, StoreContext, StoreContextMut,
    component::{
        ComponentNamedList, ComponentType, Instance, Lift, LinkerInstance, Lower, WasmList,
        WasmStr,
        types::{ComponentFunc, Type},
    },
};

use crate::{
    error::{Error, Resource, Result},
    hop::{self, Crossing, Import},
    limits::Limits,
    payload::{Entry, Payload},
    state::Core,
};

const CONTAINER_BYTES: usize = 8;
const MIN_DEPTH: usize = 3;

pub(crate) trait Leaf: ComponentType + Lift + Lower + Send + Sync + Sized + 'static {
    type Lifted: ComponentType + Lift + Send + Sync + 'static;

    fn is(ty: &Type) -> bool;

    fn read(
        lifted: &Self::Lifted,
        store: StoreContext<'_, SharedCtx>,
        budget: &mut usize,
    ) -> wasmtime::Result<Result<Self>>;

    fn counted(&self, budget: &mut usize) -> Result<()>;
}

fn spend(budget: &mut usize, bytes: usize) -> Result<()> {
    *budget = budget
        .checked_sub(bytes)
        .ok_or(Error::Budget(Resource::ValueSize))?;
    Ok(())
}

impl Leaf for Vec<u8> {
    type Lifted = WasmList<u8>;

    fn is(ty: &Type) -> bool {
        matches!(ty, Type::List(list) if list.ty() == Type::U8)
    }

    fn read(
        lifted: &WasmList<u8>,
        store: StoreContext<'_, SharedCtx>,
        budget: &mut usize,
    ) -> wasmtime::Result<Result<Self>> {
        let cost = CONTAINER_BYTES.saturating_add(lifted.len());
        Ok(spend(budget, cost).map(|()| lifted.as_le_slice(store).to_vec()))
    }

    fn counted(&self, budget: &mut usize) -> Result<()> {
        spend(budget, CONTAINER_BYTES.saturating_add(self.len()))
    }
}

impl Leaf for String {
    type Lifted = WasmStr;

    fn is(ty: &Type) -> bool {
        matches!(ty, Type::String)
    }

    fn read(
        lifted: &WasmStr,
        store: StoreContext<'_, SharedCtx>,
        budget: &mut usize,
    ) -> wasmtime::Result<Result<Self>> {
        let text = lifted.to_str(store)?;
        let cost = CONTAINER_BYTES.saturating_add(text.len());
        Ok(spend(budget, cost).map(|()| text.into_owned()))
    }

    fn counted(&self, budget: &mut usize) -> Result<()> {
        spend(budget, CONTAINER_BYTES.saturating_add(self.len()))
    }
}

macro_rules! number {
    ($ty:ty, $case:ident) => {
        impl Leaf for $ty {
            type Lifted = $ty;

            fn is(ty: &Type) -> bool {
                matches!(ty, Type::$case)
            }

            fn read(
                lifted: &$ty,
                _store: StoreContext<'_, SharedCtx>,
                budget: &mut usize,
            ) -> wasmtime::Result<Result<Self>> {
                Ok(spend(budget, size_of::<$ty>()).map(|()| *lifted))
            }

            fn counted(&self, budget: &mut usize) -> Result<()> {
                spend(budget, size_of::<$ty>())
            }
        }
    };
}

number!(u32, U32);
number!(u64, U64);

impl Leaf for std::result::Result<Vec<u8>, String> {
    type Lifted = std::result::Result<WasmList<u8>, WasmStr>;

    fn is(ty: &Type) -> bool {
        let Type::Result(result) = ty else {
            return false;
        };
        result.ok().is_some_and(|ok| <Vec<u8> as Leaf>::is(&ok))
            && result.err().is_some_and(|err| String::is(&err))
    }

    fn read(
        lifted: &Self::Lifted,
        store: StoreContext<'_, SharedCtx>,
        budget: &mut usize,
    ) -> wasmtime::Result<Result<Self>> {
        if let Err(error) = spend(budget, CONTAINER_BYTES) {
            return Ok(Err(error));
        }
        Ok(match lifted {
            Ok(bytes) => <Vec<u8> as Leaf>::read(bytes, store, budget)?.map(Ok),
            Err(text) => String::read(text, store, budget)?.map(Err),
        })
    }

    fn counted(&self, budget: &mut usize) -> Result<()> {
        spend(budget, CONTAINER_BYTES)?;
        match self {
            Ok(bytes) => bytes.counted(budget),
            Err(text) => text.counted(budget),
        }
    }
}

pub(crate) trait Args: ComponentNamedList + Lower + Send + Sync + Sized + 'static {
    type Lifted: ComponentNamedList + Lift + Send + Sync + 'static;

    fn are(types: &[Type]) -> bool;

    fn read(
        lifted: &Self::Lifted,
        store: StoreContext<'_, SharedCtx>,
        budget: &mut usize,
    ) -> wasmtime::Result<Result<Self>>;
}

impl<A: Leaf> Args for (A,) {
    type Lifted = (A::Lifted,);

    fn are(types: &[Type]) -> bool {
        matches!(types, [first] if A::is(first))
    }

    fn read(
        lifted: &Self::Lifted,
        store: StoreContext<'_, SharedCtx>,
        budget: &mut usize,
    ) -> wasmtime::Result<Result<Self>> {
        Ok(A::read(&lifted.0, store, budget)?.map(|first| (first,)))
    }
}

impl<A: Leaf, B: Leaf> Args for (A, B) {
    type Lifted = (A::Lifted, B::Lifted);

    fn are(types: &[Type]) -> bool {
        matches!(types, [first, second] if A::is(first) && B::is(second))
    }

    fn read(
        lifted: &Self::Lifted,
        mut store: StoreContext<'_, SharedCtx>,
        budget: &mut usize,
    ) -> wasmtime::Result<Result<Self>> {
        let first = A::read(&lifted.0, reborrow(&mut store), budget)?;
        let second = B::read(&lifted.1, store, budget)?;
        Ok(first.and_then(|first| Ok((first, second?))))
    }
}

fn reborrow<'a>(store: &'a mut StoreContext<'_, SharedCtx>) -> StoreContext<'a, SharedCtx> {
    <StoreContext<'_, SharedCtx> as AsContext>::as_context(store)
}

pub(crate) struct Block<A, R> {
    args: A,
    reply: PhantomData<fn() -> R>,
}

impl<A: Args, R: Leaf> Payload for Block<A, R>
where
    (R,): ComponentNamedList + Lift,
{
    type Reply = (R,);

    async fn call(
        self,
        store: &mut Store<SharedCtx>,
        instance: Instance,
        entry: Entry,
        limits: &Limits,
    ) -> wasmtime::Result<Result<(R,)>> {
        let func = instance.get_typed_func::<A, (R,)>(&mut *store, entry.index)?;
        let (reply,) = func.call_async(&mut *store, self.args).await?;
        let mut budget = limits.max_value_bytes;
        Ok(reply.counted(&mut budget).map(|()| (reply,)))
    }
}

struct Lifted<A: Args, R> {
    handles: A::Lifted,
    reply: PhantomData<fn() -> R>,
}

impl<A: Args, R: Leaf> Crossing for Lifted<A, R>
where
    (R,): ComponentNamedList + Lift + Lower,
{
    type Payload = Block<A, R>;

    fn collect(
        self,
        store: &mut StoreContextMut<'_, SharedCtx>,
        limits: &Limits,
    ) -> wasmtime::Result<Result<Block<A, R>>> {
        let mut budget = limits.max_value_bytes;
        Ok(
            A::read(&self.handles, store.as_context(), &mut budget)?.map(|args| Block {
                args,
                reply: PhantomData,
            }),
        )
    }
}

fn bind<A: Args, R: Leaf>(
    linker: &mut LinkerInstance<'_, SharedCtx>,
    core: &Weak<Core>,
    import: Arc<Import>,
) -> wasmtime::Result<bool>
where
    (R,): ComponentNamedList + Lift + Lower + 'static,
{
    let core = core.clone();
    let name = import.function.clone();
    linker.func_wrap_async(&name, move |store, handles: A::Lifted| {
        let core = core.clone();
        let import = import.clone();
        Box::new(async move {
            let core = core
                .upgrade()
                .ok_or_else(|| wasmtime::format_err!("runtime is gone"))?;
            let lifted = Lifted::<A, R> {
                handles,
                reply: PhantomData,
            };
            hop::dispatch(core, store, import, lifted).await
        })
    })?;
    Ok(true)
}

fn bind_reply<A: Args>(
    linker: &mut LinkerInstance<'_, SharedCtx>,
    core: &Weak<Core>,
    import: Arc<Import>,
    result: &Type,
) -> wasmtime::Result<bool> {
    if <Vec<u8> as Leaf>::is(result) {
        bind::<A, Vec<u8>>(linker, core, import)
    } else if String::is(result) {
        bind::<A, String>(linker, core, import)
    } else if u32::is(result) {
        bind::<A, u32>(linker, core, import)
    } else if <std::result::Result<Vec<u8>, String> as Leaf>::is(result) {
        bind::<A, std::result::Result<Vec<u8>, String>>(linker, core, import)
    } else {
        Ok(false)
    }
}

type Matches = fn(&[Type]) -> bool;

type Binder = fn(
    &mut LinkerInstance<'_, SharedCtx>,
    &Weak<Core>,
    Arc<Import>,
    &Type,
) -> wasmtime::Result<bool>;

fn shape<A: Args>() -> (Matches, Binder) {
    (A::are, bind_reply::<A>)
}

pub(crate) fn link(
    linker: &mut LinkerInstance<'_, SharedCtx>,
    core: &Weak<Core>,
    import: Arc<Import>,
    func: &ComponentFunc,
    max_depth: usize,
) -> wasmtime::Result<bool> {
    let params: Vec<Type> = func.params().map(|(_, ty)| ty).collect();
    let results: Vec<Type> = func.results().collect();
    let ([result], true) = (results.as_slice(), max_depth >= MIN_DEPTH) else {
        return Ok(false);
    };
    let shapes = [
        shape::<(Vec<u8>,)>(),
        shape::<(String,)>(),
        shape::<(u32,)>(),
        shape::<(u64,)>(),
        shape::<(String, Vec<u8>)>(),
    ];
    match shapes.into_iter().find(|(are, _)| are(&params)) {
        Some((_, bind)) => bind(linker, core, import, result),
        None => Ok(false),
    }
}
