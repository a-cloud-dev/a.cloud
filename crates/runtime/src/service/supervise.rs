use std::{
    sync::Arc,
    time::{Duration, SystemTime},
};

use tokio::{sync::watch, time::Instant};
use tokio_util::sync::CancellationToken;

use super::{
    ServiceHost,
    limits::ServiceLimits,
    link::{PART, RUN},
    room::Room,
};
use crate::{
    error::{Error, Limit, Resource, Result},
    execute::classify,
    pool::Loaded,
    state::{Core, too_many_parts},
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
    pub(super) state: watch::Sender<ServiceState>,
    pub(super) room: watch::Sender<Option<Arc<Room>>>,
    pub(super) stop: CancellationToken,
}

impl Supervisor {
    pub(super) async fn run(self) {
        let last = tokio::select! {
            biased;
            () = self.stop.cancelled() => ServiceState::Stopped,
            reason = self.keep_running() => ServiceState::Off { reason },
        };
        self.leave(last);
    }

    async fn keep_running(&self) -> String {
        let mut failures = 0;
        loop {
            let started = Instant::now();
            let Some(reason) = self.once().await else {
                self.wait_for_a_seat().await;
                continue;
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

    async fn wait_for_a_seat(&self) {
        loop {
            self.leave(ServiceState::Pausing {
                reason: too_many_parts().to_string(),
                until: SystemTime::now() + LOOK,
            });
            tokio::time::sleep(LOOK).await;
            if self.core.has_free_seat() {
                return;
            }
        }
    }

    fn leave(&self, state: ServiceState) {
        if let Some(room) = self.room.send_replace(None) {
            room.end();
        }
        self.state.send_replace(state);
    }

    async fn once(&self) -> Option<String> {
        let room = Room::new(
            self.limits.clone(),
            self.host.clone(),
            self.core.shared.clone(),
        );
        let ended = tokio::select! {
            ended = self.core.permanent(&self.loaded, &room) => ended,
            never = self.open_when_ready(&room) => match never {},
            () = overdue(&room) => Err(Error::Deadline),
        };
        room.end();
        Some(match ended {
            Err(Error::Overloaded(Limit::Parts)) => return None,
            Ok(()) => "it ended by itself".to_owned(),
            Err(Error::Budget(Resource::Fuel) | Error::Deadline) => {
                "it did not finish handling an event in time".to_owned()
            }
            Err(Error::Budget(Resource::Memory)) => "it used too much memory".to_owned(),
            Err(error) => error.to_string(),
        })
    }

    async fn open_when_ready(&self, room: &Arc<Room>) -> std::convert::Infallible {
        room.becomes_ready().await;
        self.room.send_replace(Some(room.clone()));
        self.state.send_replace(ServiceState::Running);
        std::future::pending().await
    }
}

async fn overdue(room: &Room) {
    while room.busy_for() < room.limits.event_time {
        tokio::time::sleep(LOOK.min(room.limits.event_time)).await;
    }
}

impl Core {
    async fn permanent(self: &Arc<Self>, loaded: &Loaded, room: &Arc<Room>) -> Result<()> {
        let mut guest = self.fresh_guest(loaded, room.limits.event_fuel).await?;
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
        ended.map_err(|error| classify(&error, guest.memory.happened()))
    }
}
