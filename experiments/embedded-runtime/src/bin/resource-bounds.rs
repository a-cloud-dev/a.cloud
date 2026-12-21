use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use wash_runtime::engine::Engine;
use wash_runtime::wasmtime::{
    Store, StoreLimits, StoreLimitsBuilder, Trap, UpdateDeadline,
    component::{Component, Instance, Linker},
};

const PAGE: usize = 65_536;
const GUEST: &str = r#"
(component
  (import "mark" (func $mark (param "done" u32)))
  (core func $mark (canon lower (func $mark)))
  (core module $module
    (import "host" "mark" (func $mark (param i32)))
    (memory 1 4)
    (func (export "compute") (param $rounds i32) (result i32)
      (local $sum i32)
      i32.const 0 call $mark
      block $done
        loop $next
          local.get $rounds i32.eqz br_if $done
          local.get $sum i32.const 1 i32.add local.set $sum
          local.get $rounds i32.const 1 i32.sub local.set $rounds
          br $next
        end
      end
      i32.const 1 call $mark
      local.get $sum)
    (func (export "grow") (param $pages i32) (result i32) local.get $pages memory.grow)
    (func (export "size") (result i32) memory.size))
  (core instance $i (instantiate $module (with "host" (instance (export "mark" (func $mark))))))
  (func (export "compute") (param "rounds" u32) (result u32) (canon lift (core func $i "compute")))
  (func (export "grow") (param "pages" u32) (result s32) (canon lift (core func $i "grow")))
  (func (export "size") (result u32) (canon lift (core func $i "size"))))
"#;

struct State {
    limits: StoreLimits,
    started: Arc<AtomicBool>,
    completed: Arc<AtomicBool>,
}

async fn instantiate(engine: &Engine, component: &Component) -> Result<(Store<State>, Instance)> {
    let compiler = engine.inner();
    let mut store = Store::new(
        compiler,
        State {
            limits: StoreLimitsBuilder::new()
                .memory_size(2 * PAGE)
                .memories(1)
                .build(),
            started: Arc::default(),
            completed: Arc::default(),
        },
    );
    store.limiter(|state| &mut state.limits);
    store.set_fuel(10_000_000_000)?;
    store.set_epoch_deadline(1_000_000);
    let mut linker: Linker<State> = Linker::new(compiler);
    linker.root().func_wrap("mark", |store, (done,): (u32,)| {
        let marker = if done == 0 {
            &store.data().started
        } else {
            &store.data().completed
        };
        marker.store(true, Ordering::Release);
        Ok(())
    })?;
    let instance = linker.instantiate_async(&mut store, component).await?;
    Ok((store, instance))
}

async fn memory(engine: &Engine, component: &Component) -> Result<()> {
    let (mut store, instance) = instantiate(engine, component).await?;
    let grow = instance.get_typed_func::<(u32,), (i32,)>(&mut store, "grow")?;
    let size = instance.get_typed_func::<(), (u32,)>(&mut store, "size")?;
    ensure!(grow.call_async(&mut store, (1,)).await? == (1,));
    ensure!(grow.call_async(&mut store, (1,)).await? == (-1,));
    ensure!(size.call_async(&mut store, ()).await? == (2,));
    let (mut independent, other) = instantiate(engine, component).await?;
    let other_size = other.get_typed_func::<(), (u32,)>(&mut independent, "size")?;
    ensure!(other_size.call_async(&mut independent, ()).await? == (1,));
    Ok(())
}

async fn fuel(engine: &Engine, component: &Component) -> Result<()> {
    let (mut store, instance) = instantiate(engine, component).await?;
    let compute = instance.get_typed_func::<(u32,), (u32,)>(&mut store, "compute")?;
    store.set_fuel(1_000)?;
    ensure!(compute.call_async(&mut store, (16,)).await? == (16,));
    let (mut bounded, instance) = instantiate(engine, component).await?;
    let compute = instance.get_typed_func::<(u32,), (u32,)>(&mut bounded, "compute")?;
    bounded.set_fuel(1_000)?;
    let err = compute
        .call_async(&mut bounded, (10_000,))
        .await
        .err()
        .context("fuel did not interrupt")?;
    ensure!(
        matches!(err.downcast_ref::<Trap>(), Some(Trap::OutOfFuel)),
        "{err:#}"
    );
    ensure!(!bounded.data().completed.load(Ordering::Acquire));
    Ok(())
}

async fn cancellation(engine: &Engine, component: &Component) -> Result<()> {
    let (mut store, instance) = instantiate(engine, component).await?;
    let compute = instance.get_typed_func::<(u32,), (u32,)>(&mut store, "compute")?;
    let started = Arc::clone(&store.data().started);
    let completed = Arc::clone(&store.data().completed);
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    store.set_epoch_deadline(1);
    store.epoch_deadline_callback(move |_| {
        Ok(if flag.load(Ordering::Acquire) {
            UpdateDeadline::Interrupt
        } else {
            UpdateDeadline::Continue(1)
        })
    });
    let compiler = engine.inner().clone();
    let trigger = std::thread::spawn(move || {
        let start = std::time::Instant::now();
        while !started.load(Ordering::Acquire) && start.elapsed() < Duration::from_secs(3) {
            std::thread::yield_now();
        }
        let entered = started.load(Ordering::Acquire);
        cancel.store(true, Ordering::Release);
        compiler.increment_epoch();
        entered
    });
    let outcome = compute.call_async(&mut store, (100_000_000,)).await;
    ensure!(trigger.join().unwrap_or(false), "guest did not start");
    let err = outcome.err().context("cancellation did not interrupt")?;
    ensure!(
        matches!(err.downcast_ref::<Trap>(), Some(Trap::Interrupt)),
        "{err:#}"
    );
    ensure!(
        !completed.load(Ordering::Acquire),
        "completion callback ran after cancellation"
    );
    fuel(engine, component).await?;
    Ok(())
}

async fn deadline(engine: &Engine, component: &Component) -> Result<()> {
    let (mut store, instance) = instantiate(engine, component).await?;
    let compute = instance.get_typed_func::<(u32,), (u32,)>(&mut store, "compute")?;
    let started_at = std::time::Instant::now();
    let deadline = started_at + Duration::from_millis(20);
    store.set_epoch_deadline(1);
    store.epoch_deadline_callback(move |_| {
        Ok(if std::time::Instant::now() >= deadline {
            UpdateDeadline::Interrupt
        } else {
            UpdateDeadline::Continue(1)
        })
    });
    let outcome = compute.call_async(&mut store, (100_000_000,)).await;
    let err = outcome.err().context("wall deadline did not interrupt")?;
    ensure!(
        matches!(err.downcast_ref::<Trap>(), Some(Trap::Interrupt)),
        "{err:#}"
    );
    ensure!(!store.data().completed.load(Ordering::Acquire));
    println!(
        "explicit guest epoch deadline observed after {:?}",
        started_at.elapsed()
    );
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let engine = Engine::builder().with_fuel_consumption(true).build()?;
    let component = Component::new(engine.inner(), wat::parse_str(GUEST)?)?;
    fuel(&engine, &component).await?;
    memory(&engine, &component).await?;
    cancellation(&engine, &component).await?;
    deadline(&engine, &component).await?;
    println!(
        "explicit Wasmtime store limits via wash engine: fuel trap, memory cap, targeted epoch interrupt"
    );
    Ok(())
}
