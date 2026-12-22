use std::future::Future;

use wash_runtime::engine::ctx::SharedCtx;
use wasmtime::{
    Store,
    component::{ComponentExportIndex, Instance, Val},
};

use crate::{error::Result, limits::Limits, values};

pub(crate) struct Entry {
    pub(crate) index: ComponentExportIndex,
    pub(crate) results: usize,
}

pub(crate) trait Payload: Send {
    type Reply: Send;

    fn call(
        self,
        store: &mut Store<SharedCtx>,
        instance: Instance,
        entry: Entry,
        limits: &Limits,
    ) -> impl Future<Output = wasmtime::Result<Result<Self::Reply>>> + Send;
}

impl Payload for &[Val] {
    type Reply = Vec<Val>;

    async fn call(
        self,
        store: &mut Store<SharedCtx>,
        instance: Instance,
        entry: Entry,
        limits: &Limits,
    ) -> wasmtime::Result<Result<Vec<Val>>> {
        let func = instance
            .get_func(&mut *store, entry.index)
            .ok_or_else(|| wasmtime::format_err!("export is not a function"))?;
        let mut results = vec![Val::Bool(false); entry.results];
        func.call_async(&mut *store, self, &mut results).await?;
        Ok(values::check(&results, limits).map(|_| results))
    }
}
