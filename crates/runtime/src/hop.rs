use std::sync::Arc;

use wash_runtime::engine::ctx::SharedCtx;
use wasmtime::{
    StoreContextMut,
    component::{
        Val,
        types::{ComponentFunc, Type},
    },
};

use crate::{
    auth::Denial,
    error::{Error, Resource, Result},
    execute::Target,
    frame::Frame,
    limits::Limits,
    payload::Payload,
    platform::{self, Fault, FaultKind},
    recording::{Hop, Recording},
    state::Core,
    values,
};

pub(crate) struct Import {
    pub(crate) interface: Arc<str>,
    pub(crate) function: Arc<str>,
    pub(crate) tells_failures: bool,
}

struct Failure {
    error: Error,
    told: Option<FaultKind>,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self { error, told: None }
    }
}

impl From<Denial> for Failure {
    fn from(denial: Denial) -> Self {
        let kind = if denial.is_unavailable {
            FaultKind::Unavailable
        } else {
            FaultKind::Denied
        };
        Self {
            error: Error::Denied(denial.reason),
            told: Some(kind),
        }
    }
}

impl Failure {
    fn absent() -> Self {
        Self {
            error: Error::Absent,
            told: Some(FaultKind::Unavailable),
        }
    }

    fn of_provider(error: Error) -> Self {
        let ends_the_request =
            matches!(error, Error::Budget(_) | Error::Deadline | Error::Cancelled);
        Self {
            error,
            told: (!ends_the_request).then_some(FaultKind::Unavailable),
        }
    }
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

const UNAVAILABLE: &str = "unavailable";

enum Refusal {
    Told(Fault),
    Absent,
}

pub(crate) async fn dynamic(
    core: Arc<Core>,
    store: StoreContextMut<'_, SharedCtx>,
    import: Arc<Import>,
    declared: ComponentFunc,
    params: &[Val],
    results: &mut [Val],
) -> wasmtime::Result<()> {
    let values = match attempt(core, store, import, params).await? {
        Ok(values) => values,
        Err(Refusal::Told(fault)) => vec![fault.encode()],
        Err(Refusal::Absent) => vec![absent(&declared)?],
    };
    if values.len() != results.len() {
        return Err(wasmtime::format_err!("provider result count differs"));
    }
    results
        .iter_mut()
        .zip(values)
        .for_each(|(slot, value)| *slot = value);
    Ok(())
}

fn absent(declared: &ComponentFunc) -> wasmtime::Result<Val> {
    let failure = match declared.results().next() {
        Some(Type::Result(result)) => result.err(),
        _ => None,
    };
    let has_the_case = matches!(failure, Some(Type::Variant(cases))
        if cases.cases().any(|case| case.name == UNAVAILABLE && case.ty.is_none()));
    if !has_the_case {
        return Err(wasmtime::format_err!("{}", Error::Absent));
    }
    let failure = Val::Variant(UNAVAILABLE.to_owned(), None);
    Ok(Val::Result(Err(Some(Box::new(failure)))))
}

pub(crate) async fn dispatch<C: Crossing>(
    core: Arc<Core>,
    store: StoreContextMut<'_, SharedCtx>,
    import: Arc<Import>,
    carried: C,
) -> wasmtime::Result<Reply<C>> {
    attempt(core, store, import, carried)
        .await?
        .map_err(|refusal| match refusal {
            Refusal::Told(fault) => wasmtime::format_err!("{}", fault.message),
            Refusal::Absent => wasmtime::format_err!("{}", Error::Absent),
        })
}

async fn attempt<C: Crossing>(
    core: Arc<Core>,
    mut store: StoreContextMut<'_, SharedCtx>,
    import: Arc<Import>,
    carried: C,
) -> wasmtime::Result<Result<Reply<C>, Refusal>> {
    let id = &store.data().active_ctx.store_id;
    let Some(frame) = core.frame(id) else {
        let told = core.missing_frame(id).filter(|_| import.tells_failures);
        return told
            .map(|fault| Err(Refusal::Told(fault)))
            .ok_or_else(|| wasmtime::format_err!("no invocation context"));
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
            Ok(Ok(reply))
        }
        Err(Failure { error, told }) => {
            recording.finish(Err(error.clone()));
            if let Some(kind) = told.filter(|_| import.tells_failures) {
                frame.chain.forget_failure();
                return Ok(Err(Refusal::Told(Fault::new(kind, error.to_string()))));
            }
            if matches!(error, Error::Absent) {
                return Ok(Err(Refusal::Absent));
            }
            frame.chain.fail(error.clone());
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
) -> Result<Reply<C>, Failure> {
    frame.chain.take_hop(core.limits.max_hops)?;
    if platform::holds_transaction(&frame.session).await {
        return Err(Error::TransactionOpen.into());
    }
    if frame.path.len() >= core.limits.max_call_depth {
        return Err(Error::Budget(Resource::CallDepth).into());
    }
    let generation = &frame.chain.generation;
    if generation.is_absent(&recording.subject.request) {
        return Err(Failure::absent());
    }
    let provider = core
        .authorizer
        .authorize(&recording.subject.request)
        .await
        .map_err(|denial| {
            if denial.is_provider_gone && generation.is_optional(&recording.subject.request) {
                Failure::absent()
            } else {
                Failure::from(denial)
            }
        })?;
    recording.subject.provider = Some(provider.clone());
    if frame.path.contains(&provider.plugin) {
        return Err(Error::Incompatible("a plugin cannot be entered twice".into()).into());
    }
    let payload = carried
        .collect(store, &core.limits)
        .map_err(|error| Error::Trap(format!("{error:#}")))??;
    let loaded = frame
        .chain
        .generation
        .target(&recording.subject.request, &provider)
        .map_err(Failure::of_provider)?;
    let _permit = core
        .gate
        .enter_nested(&provider.plugin)
        .map_err(Failure::of_provider)?;
    let fuel = store.get_fuel().map_err(unavailable)?;
    let target = Target {
        loaded,
        export: &provider.export,
        function: &recording.subject.request.function,
        limits: &core.limits,
    };
    let child = frame.child(provider.plugin.clone(), provider.digest.clone());
    let session = child.session.clone();
    let (outcome, remaining) = core.run_guest(child, target, payload, fuel).await;
    platform::close(&session).await;
    store.set_fuel(remaining).map_err(unavailable)?;
    recording.fuel_used = fuel.saturating_sub(remaining);
    outcome.map_err(Failure::of_provider)
}

fn unavailable(error: wasmtime::Error) -> Error {
    Error::Unavailable(error.to_string())
}
