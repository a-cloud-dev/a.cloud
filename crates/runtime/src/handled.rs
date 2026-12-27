use wash_runtime::engine::ctx::SharedCtx;
use wasmtime::{
    AsContext, Store,
    component::{ComponentNamedList, ComponentType, Instance, Lift, Lower, Val, WasmList},
};

use crate::{
    error::{Error, Resource, Result},
    limits::Limits,
    payload::{Entry, Payload},
};

mod shapes;

use shapes::{Delivery, HttpRequest, ServeRequest};

pub(crate) struct Answered {
    pub(crate) results: Vec<Val>,
    pub(crate) block: Option<Vec<u8>>,
}

#[derive(Clone, Copy)]
pub(crate) enum Arguments<'a> {
    Values(&'a [Val]),
    Handled(&'a [Val], Option<&'a [u8]>),
}

trait Handler: ComponentType + Lower + Send + Sync + Sized + 'static {
    type Answer: ComponentType + Lift + Send + Sync + 'static;

    fn read(argument: &Val, block: Option<&[u8]>) -> Option<Self>;

    fn answered(
        answer: Self::Answer,
        store: &Store<SharedCtx>,
        limits: &Limits,
    ) -> Result<Answered>;
}

fn copied(bytes: &WasmList<u8>, store: &Store<SharedCtx>, limits: &Limits) -> Result<Vec<u8>> {
    if bytes.len() > limits.max_value_bytes {
        return Err(Error::Budget(Resource::ValueSize));
    }
    Ok(bytes.as_le_slice(store.as_context()).to_vec())
}

async fn handled<H: Handler>(
    store: &mut Store<SharedCtx>,
    instance: Instance,
    entry: &Entry,
    (argument, block, limits): (&Val, Option<&[u8]>, &Limits),
) -> Option<wasmtime::Result<Result<Answered>>>
where
    (H,): ComponentNamedList + Lower,
    (H::Answer,): ComponentNamedList + Lift,
{
    let func = instance
        .get_typed_func::<(H,), (H::Answer,)>(&mut *store, entry.index)
        .ok()?;
    let Some(request) = H::read(argument, block) else {
        return Some(Err(wasmtime::format_err!(
            "the request does not fit its handler"
        )));
    };
    Some(match func.call_async(&mut *store, (request,)).await {
        Ok((answer,)) => Ok(H::answered(answer, store, limits)),
        Err(error) => Err(error),
    })
}

impl Payload for Arguments<'_> {
    type Reply = Answered;

    async fn call(
        self,
        store: &mut Store<SharedCtx>,
        instance: Instance,
        entry: Entry,
        limits: &Limits,
    ) -> wasmtime::Result<Result<Answered>> {
        let (args, block) = match self {
            Self::Values(args) => {
                let called = args.call(store, instance, entry, limits).await?;
                return Ok(called.map(|results| Answered {
                    results,
                    block: None,
                }));
            }
            Self::Handled(args, block) => (args, block),
        };
        let [argument] = args else {
            return Err(wasmtime::format_err!("a handler takes one argument"));
        };
        let given = (argument, block, limits);
        if let Some(done) = handled::<ServeRequest>(store, instance, &entry, given).await {
            return done;
        }
        if let Some(done) = handled::<HttpRequest>(store, instance, &entry, given).await {
            return done;
        }
        match handled::<Delivery>(store, instance, &entry, given).await {
            Some(done) => done,
            None => Err(wasmtime::format_err!(
                "the export is no handler that takes bytes"
            )),
        }
    }
}
