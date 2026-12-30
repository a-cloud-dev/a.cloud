use std::{sync::Weak, time::Duration};

use wash_runtime::engine::ctx::SharedCtx;
use wasmtime::{
    StoreContextMut,
    component::{ComponentType, Lift, LinkerInstance, WasmStr},
};

use super::{
    Failure, LookupKind, SignInForm, Target, Trust,
    event::Event,
    room::{Room, cost},
    sign_in::LONGEST_USER,
};
use crate::state::Core;

pub(crate) const CONNECTIONS: &str = "acloud:service/connections@1.0.0";
pub const PART: &str = "acloud:service/part@1.0.0";
pub const STEPS: &str = "acloud:service/steps@1.0.0";
pub(crate) const RUN: &str = "run";

type Store<'a> = StoreContextMut<'a, SharedCtx>;

#[derive(Debug, thiserror::Error)]
#[error("it asked for more than it takes")]
struct Flooded;

struct Seated {
    room: std::sync::Arc<Room>,
    call_fuel: u64,
}

fn seated(core: &Weak<Core>, store: &Store<'_>) -> wasmtime::Result<Seated> {
    let core = core
        .upgrade()
        .ok_or_else(|| wasmtime::format_err!("runtime is gone"))?;
    let room = core
        .room(&store.data().active_ctx.store_id)
        .ok_or_else(|| wasmtime::format_err!("only the permanent part holds connections"))?;
    Ok(Seated {
        room,
        call_fuel: core.limits.platform_call_fuel,
    })
}

fn paid(
    core: &Weak<Core>,
    store: &mut Store<'_>,
    bytes: usize,
) -> wasmtime::Result<std::sync::Arc<Room>> {
    let seated = seated(core, store)?;
    if seated.room.is_flooded() {
        return Err(Flooded.into());
    }
    let price = seated.call_fuel.saturating_add(cost(bytes));
    if seated.room.charge(price) >= store.get_fuel()? {
        return Err(wasmtime::Trap::OutOfFuel.into());
    }
    Ok(seated.room)
}

pub(crate) fn link(
    linker: &mut LinkerInstance<'_, SharedCtx>,
    core: &Weak<Core>,
) -> wasmtime::Result<()> {
    wait(linker, core)?;
    beyond_visitors(linker, core)?;
    let weak = core.clone();
    linker.func_wrap("receive", move |mut store: Store<'_>, (line,): (u64,)| {
        paid(&weak, &mut store, 0)?.receive(line);
        Ok(())
    })?;
    let weak = core.clone();
    linker.func_wrap(
        "send",
        move |mut store: Store<'_>, (line, bytes): (u64, Vec<u8>)| {
            paid(&weak, &mut store, bytes.len())?.send(line, bytes);
            Ok(())
        },
    )?;
    let weak = core.clone();
    linker.func_wrap(
        "secure",
        move |mut store: Store<'_>, (line, last): (u64, Vec<u8>)| {
            paid(&weak, &mut store, last.len())?.secure(line, last);
            Ok(())
        },
    )?;
    let weak = core.clone();
    linker.func_wrap("close", move |mut store: Store<'_>, (line,): (u64,)| {
        paid(&weak, &mut store, 0)?.close(line);
        Ok(())
    })?;
    let weak = core.clone();
    linker.func_wrap(
        "listen",
        move |mut store: Store<'_>, (line, name): (u64, String)| {
            Ok((paid(&weak, &mut store, name.len())?.listen(line, name),))
        },
    )?;
    let weak = core.clone();
    linker.func_wrap(
        "identified",
        move |mut store: Store<'_>, (line,): (u64,)| {
            paid(&weak, &mut store, 0)?.identified(line);
            Ok(())
        },
    )?;
    let weak = core.clone();
    linker.func_wrap(
        "sign-in",
        move |mut store: Store<'_>, (line, name, password): (u64, String, String)| {
            let bytes = name.len().saturating_add(password.len());
            paid(&weak, &mut store, bytes)?.sign_in(line, name, password);
            Ok(())
        },
    )?;
    let weak = core.clone();
    linker.func_wrap(
        "step",
        move |mut store: Store<'_>, (name, input, by): (String, Vec<u8>, Option<u64>)| {
            let room = paid(&weak, &mut store, name.len().saturating_add(input.len()))?;
            Ok((room.step(name, input, by),))
        },
    )
}

type Destination = (WasmStr, WasmStr, u16, Option<Trust>);

const LONGEST_TARGET_NAME: usize = 40;
const LONGEST_HOST: usize = 253;
const LONGEST_KEY_NAME: usize = 64;
const LONGEST_WORKER_NAME: usize = 64;
const LONGEST_TROUBLE: usize = 500;

fn short(store: &Store<'_>, text: &WasmStr, most: usize) -> wasmtime::Result<Option<String>> {
    let text = text.to_str(store)?;
    let is_short = (1..=most).contains(&text.len());
    Ok(is_short.then(|| text.into_owned()))
}

fn outward(linker: &mut LinkerInstance<'_, SharedCtx>, core: &Weak<Core>) -> wasmtime::Result<()> {
    let weak = core.clone();
    linker.func_wrap(
        "connect",
        move |mut store: Store<'_>, (name, host, port, encrypted): Destination| {
            let room = paid(&weak, &mut store, LONGEST_HOST)?;
            let name = short(&store, &name, LONGEST_TARGET_NAME)?;
            let host = short(&store, &host, LONGEST_HOST)?;
            let line = match name.zip(host) {
                Some((name, host)) => room.connect(Target { name, host, port }, encrypted),
                None => room.connect_refused(Failure::Invalid),
            };
            Ok((line,))
        },
    )?;
    let weak = core.clone();
    linker.func_wrap(
        "encrypt",
        move |mut store: Store<'_>, (line, trust): (u64, Trust)| {
            paid(&weak, &mut store, 0)?.encrypt(line, trust);
            Ok(())
        },
    )?;
    let weak = core.clone();
    linker.func_wrap(
        "look-up",
        move |mut store: Store<'_>, (kind, name): (LookupKind, WasmStr)| {
            let room = paid(&weak, &mut store, LONGEST_HOST)?;
            let lookup = match short(&store, &name, LONGEST_HOST)? {
                Some(name) => room.look_up(kind, name),
                None => room.look_up_refused(Failure::Invalid),
            };
            Ok((lookup,))
        },
    )
}

#[derive(ComponentType, Lift)]
#[component(variant)]
enum GivenForm {
    #[component(name = "plain")]
    Plain(WasmStr),
    #[component(name = "login")]
    Login,
}

fn secrets(linker: &mut LinkerInstance<'_, SharedCtx>, core: &Weak<Core>) -> wasmtime::Result<()> {
    let weak = core.clone();
    linker.func_wrap(
        "send-secret",
        move |mut store: Store<'_>, (line, name, form): (u64, WasmStr, GivenForm)| {
            let room = paid(&weak, &mut store, LONGEST_KEY_NAME + LONGEST_USER)?;
            let name = short(&store, &name, LONGEST_KEY_NAME)?;
            let form = match form {
                GivenForm::Plain(user) => {
                    short(&store, &user, LONGEST_USER)?.map(SignInForm::Plain)
                }
                GivenForm::Login => Some(SignInForm::Login),
            };
            Ok((room.send_secret(line, name, form),))
        },
    )
}

fn beyond_visitors(
    linker: &mut LinkerInstance<'_, SharedCtx>,
    core: &Weak<Core>,
) -> wasmtime::Result<()> {
    outward(linker, core)?;
    secrets(linker, core)?;
    work(linker, core)
}

fn work(linker: &mut LinkerInstance<'_, SharedCtx>, core: &Weak<Core>) -> wasmtime::Result<()> {
    let weak = core.clone();
    linker.func_wrap("attend", move |mut store: Store<'_>, (): ()| {
        Ok((paid(&weak, &mut store, 0)?.attend(),))
    })?;
    let weak = core.clone();
    linker.func_wrap(
        "trouble",
        move |mut store: Store<'_>, (worker, text): (WasmStr, Option<WasmStr>)| {
            let room = paid(&weak, &mut store, LONGEST_TROUBLE)?;
            let worker = short(&store, &worker, LONGEST_WORKER_NAME)?;
            let text = text
                .map(|text| begin_of(&store, &text, LONGEST_TROUBLE))
                .transpose()?;
            if let Some(worker) = worker {
                room.trouble(worker, text);
            }
            Ok(())
        },
    )
}

fn begin_of(store: &Store<'_>, text: &WasmStr, most: usize) -> wasmtime::Result<String> {
    let text = text.to_str(store)?;
    Ok(text[..text.floor_char_boundary(most)].to_owned())
}

fn wait(linker: &mut LinkerInstance<'_, SharedCtx>, core: &Weak<Core>) -> wasmtime::Result<()> {
    let weak = core.clone();
    linker.func_wrap_async(
        "wait",
        move |mut store: Store<'_>, (longest,): (Option<u32>,)| {
            let weak = weak.clone();
            Box::new(async move {
                let room = seated(&weak, &store)?.room;
                let longest = longest.map(|longest| Duration::from_millis(longest.into()));
                let events: Vec<Event> = room.wait(longest).await;
                store.set_fuel(room.limits.event_fuel)?;
                room.settle();
                Ok((events,))
            })
        },
    )?;
    breathe(linker, core)
}

fn breathe(linker: &mut LinkerInstance<'_, SharedCtx>, core: &Weak<Core>) -> wasmtime::Result<()> {
    let weak = core.clone();
    linker.func_wrap_async("breathe", move |mut store: Store<'_>, (): ()| {
        let weak = weak.clone();
        Box::new(async move {
            let room = paid(&weak, &mut store, 0)?;
            room.breathe().await;
            store.set_fuel(room.limits.event_fuel)?;
            room.settle();
            Ok(())
        })
    })
}
