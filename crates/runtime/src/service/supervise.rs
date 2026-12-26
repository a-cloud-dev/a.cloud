use std::{
    sync::Arc,
    time::{Duration, SystemTime},
};

use tokio::{sync::watch, time::Instant};
use tokio_util::{sync::CancellationToken, task::AbortOnDropHandle, task::TaskTracker};

use super::{
    ServiceHost,
    limits::ServiceLimits,
    link::{PART, RUN},
    paced::Paced,
    room::Room,
    share::Share,
};
use crate::{
    error::{Error, Limit, Resource, Result},
    execute::classify,
    pool::Loaded,
    state::Core,
};

const LOOK: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceState {
    Starting,
    Running,
    Pausing { reason: String, until: SystemTime },
    Off { reason: String },
    Stopped,
}

pub(super) struct Supervisor {
    pub(super) core: Arc<Core>,
    pub(super) loaded: Arc<Loaded>,
    pub(super) host: Arc<dyn ServiceHost>,
    pub(super) limits: ServiceLimits,
    pub(super) share: Arc<Share>,
    pub(super) state: watch::Sender<ServiceState>,
    pub(super) room: watch::Sender<Option<Arc<Room>>>,
    pub(super) stop: CancellationToken,
    pub(super) running: TaskTracker,
}

impl Supervisor {
    pub(super) async fn run(self) {
        let last = tokio::select! {
            biased;
            () = self.stop.cancelled() => ServiceState::Stopped,
            reason = self.keep_running() => ServiceState::Off { reason },
        };
        self.running.close();
        self.running.wait().await;
        self.leave(last);
    }

    async fn keep_running(&self) -> String {
        let mut failures = 0;
        loop {
            let started = Instant::now();
            let reason = match self.once().await {
                Ok(reason) => reason,
                Err(crowded) => {
                    self.wait_for_room(crowded).await;
                    continue;
                }
            };
            if started.elapsed() >= self.limits.steady {
                failures = 0;
            }
            failures += 1;
            if failures >= self.limits.max_failures {
                return reason;
            }
            let pause = self.limits.pause(failures);
            self.leave(ServiceState::Pausing {
                reason,
                until: SystemTime::now() + pause,
            });
            tokio::time::sleep(pause).await;
        }
    }

    async fn wait_for_room(&self, mut crowded: Error) {
        loop {
            self.leave(ServiceState::Pausing {
                reason: plain(&crowded),
                until: SystemTime::now() + LOOK,
            });
            tokio::time::sleep(LOOK).await;
            match self.core.room_for_a_part() {
                Ok(()) => return,
                Err(error) => crowded = error,
            }
        }
    }

    fn leave(&self, state: ServiceState) {
        if let Some(room) = self.room.send_replace(None) {
            room.end();
        }
        self.state.send_replace(state);
    }

    async fn once(&self) -> Result<String> {
        let room = Room::new(
            self.limits.clone(),
            self.host.clone(),
            self.core.shared.clone(),
            self.share.clone(),
        );
        let ended = tokio::select! {
            ended = self.start(&room) => ended,
            never = self.open_when_ready(&room) => match never {},
            () = overdue(&room) => Err(Error::Deadline),
        };
        room.end();
        Ok(match ended {
            Err(error @ Error::Overloaded(_)) => return Err(error),
            Ok(()) => "it ended by itself".to_owned(),
            Err(Error::Budget(Resource::Fuel) | Error::Deadline) => {
                "it did not finish handling an event in time".to_owned()
            }
            Err(Error::Budget(Resource::Memory)) => "it used too much memory".to_owned(),
            Err(error) => error.to_string(),
        })
    }

    async fn start(&self, room: &Arc<Room>) -> Result<()> {
        let (core, loaded, room) = (self.core.clone(), self.loaded.clone(), room.clone());
        let budgets = [
            self.share.computing.clone(),
            self.core.shared.computing.clone(),
        ];
        let part = async move { core.permanent(&loaded, &room).await };
        let task = self.running.spawn(Paced::new(part, budgets));
        let ended = AbortOnDropHandle::new(task).await;
        ended.unwrap_or_else(|error| Err(Error::Trap(error.to_string())))
    }

    async fn open_when_ready(&self, room: &Arc<Room>) -> std::convert::Infallible {
        room.becomes_ready().await;
        self.room.send_replace(Some(room.clone()));
        self.state.send_replace(ServiceState::Running);
        std::future::pending().await
    }
}

fn plain(crowded: &Error) -> String {
    match crowded {
        Error::Overloaded(limit) => limit.to_string(),
        error => error.to_string(),
    }
}

async fn overdue(room: &Room) {
    while room.busy_for() < room.limits.event_time {
        tokio::time::sleep(LOOK.min(room.limits.event_time)).await;
    }
}

impl Core {
    async fn permanent(self: &Arc<Self>, loaded: &Loaded, room: &Arc<Room>) -> Result<()> {
        self.room_for_a_part()?;
        let memory = Some(&self.shared.memory);
        let mut guest = self
            .guest_within(loaded, room.limits.event_fuel, memory)
            .await?;
        let store = guest.store.data().active_ctx.store_id.clone();
        let _seated = self.seat(store, room.clone())?;
        let ran = async {
            let (index, _) = loaded.export(PART, RUN)?;
            let instance = loaded.instantiate(&mut guest.store).await?;
            let run = instance
                .get_func(&mut guest.store, index)
                .ok_or_else(|| wasmtime::format_err!("the part has no beginning"))?;
            run.call_async(&mut guest.store, &[], &mut []).await
        };
        let ended = ran.await;
        ended.map_err(|error| match classify(&error, guest.memory.happened()) {
            Error::Budget(Resource::Memory) | Error::Trap(_) if guest.memory.is_crowded() => {
                Error::Overloaded(Limit::PartMemory)
            }
            error => error,
        })
    }
}
