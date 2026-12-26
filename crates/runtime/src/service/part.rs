use std::{sync::Arc, time::Duration};

use tokio::{
    sync::{Mutex, watch},
    task::JoinHandle,
};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use super::{
    ServiceHost,
    limits::ServiceLimits,
    room::Room,
    share::Share,
    supervise::{ServiceState, Supervisor},
};
use crate::{
    error::{Error, Result},
    pool::Loaded,
    state::Core,
};

const LOOK: Duration = Duration::from_millis(20);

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
        host: Arc<dyn ServiceHost>,
        limits: ServiceLimits,
        share: Arc<Share>,
    ) -> Arc<Self> {
        let (state, seen) = watch::channel(ServiceState::Starting);
        let (room, rooms) = watch::channel(None);
        let stop = CancellationToken::new();
        let supervisor = Supervisor {
            core,
            loaded,
            host,
            limits,
            share,
            state,
            room,
            stop: stop.clone(),
            running: TaskTracker::new(),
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

    pub(super) async fn leave_bit_by_bit(&self, grace: Duration) {
        if let Some(room) = self.room() {
            let lines = room.begin_leaving(false);
            let count = u32::try_from(lines.len()).unwrap_or(u32::MAX).max(1);
            leave(&room, lines, grace / 2 / count, grace).await;
        }
        self.end().await;
    }

    pub(super) async fn leave_at_once(&self, grace: Duration) {
        if let Some(room) = self.room() {
            let lines = room.begin_leaving(true);
            leave(&room, lines, Duration::ZERO, grace).await;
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

async fn leave(room: &Room, lines: Vec<u64>, pause: Duration, grace: Duration) {
    let leaving = async {
        for line in lines {
            if room.is_empty() {
                return;
            }
            tokio::time::sleep(pause).await;
            room.ask_to_leave(line);
        }
        while !room.is_empty() {
            tokio::time::sleep(LOOK).await;
        }
    };
    let _is_empty = tokio::time::timeout(grace, leaving).await;
}

impl Drop for Part {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}
