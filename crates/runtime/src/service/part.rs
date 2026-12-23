use std::{sync::Arc, time::Duration};

use tokio::{
    sync::{Mutex, watch},
    task::JoinHandle,
};
use tokio_util::sync::CancellationToken;

use super::{
    StepRunner,
    limits::ServiceLimits,
    room::Room,
    supervise::{ServiceState, Supervisor},
};
use crate::{
    error::{Error, Result},
    pool::Loaded,
    state::Core,
};

pub(super) type Rooms = watch::Receiver<Option<Arc<Room>>>;

pub(super) struct Part {
    pub(super) state: watch::Receiver<ServiceState>,
    pub(super) rooms: Rooms,
    stop: CancellationToken,
    task: Mutex<Option<JoinHandle<()>>>,
}

impl Part {
    pub(super) fn start(
        core: Arc<Core>,
        loaded: Arc<Loaded>,
        steps: Arc<dyn StepRunner>,
        limits: ServiceLimits,
    ) -> Arc<Self> {
        let (state, seen) = watch::channel(ServiceState::Starting);
        let (room, rooms) = watch::channel(None);
        let stop = CancellationToken::new();
        let supervisor = Supervisor {
            core,
            loaded,
            steps,
            limits,
            state,
            room,
            stop: stop.clone(),
        };
        Arc::new(Self {
            state: seen,
            rooms,
            stop,
            task: Mutex::new(Some(tokio::spawn(supervisor.run()))),
        })
    }

    pub(super) fn room(&self) -> Option<Arc<Room>> {
        self.rooms.borrow().clone()
    }

    pub(super) async fn becomes_ready(&self) -> Result<()> {
        let mut state = self.state.clone();
        let settled = state
            .wait_for(|state| *state != ServiceState::Starting)
            .await
            .map(|state| state.clone())
            .unwrap_or(ServiceState::Stopped);
        match settled {
            ServiceState::Running => Ok(()),
            ServiceState::Pausing { reason, .. } | ServiceState::Off { reason } => {
                Err(Error::Unavailable(reason))
            }
            ServiceState::Starting | ServiceState::Stopped => Err(Error::Cancelled),
        }
    }

    pub(super) async fn drain(&self, grace: Duration) {
        if let Some(room) = self.room() {
            let lines = room.drain();
            let pause = grace / u32::try_from(lines.len()).unwrap_or(u32::MAX).max(1);
            for line in lines {
                if room.load().connections == 0 {
                    break;
                }
                tokio::time::sleep(pause).await;
                room.cut(line);
            }
        }
        self.end().await;
    }

    pub(super) async fn end(&self) {
        self.stop.cancel();
        if let Some(task) = self.task.lock().await.take() {
            let _ended = task.await;
        }
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}
