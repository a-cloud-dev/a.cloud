use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak, atomic::Ordering},
    time::Duration,
};

use blake3::Hash;
use bytes::Bytes;
use tokio::{
    sync::{
        Semaphore,
        watch::{self, Sender},
    },
    task::AbortHandle,
    time::{Instant, timeout_at},
};

use super::{Mapped, Shelf, child, locked, sealed::Subject};
use crate::{error::Error, helper::Ended};

const ATTEMPTS: u32 = 6;
const ENOUGH_CORES_FOR_TWO: usize = 4;
const NOT_READY: &str = "the server was too busy to prepare the app, try again";
const GIVEN_UP: &str = "the app could not be prepared on this server";

#[derive(Clone, Copy, Debug)]
pub struct Waits {
    pub attempt: Duration,
    pub pause: Duration,
    pub start: Duration,
    pub refusal: Duration,
}

impl Default for Waits {
    fn default() -> Self {
        Self {
            attempt: Duration::from_mins(10),
            pause: Duration::from_mins(1),
            start: Duration::from_secs(30),
            refusal: Duration::from_mins(10),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    NotBegun,
    FirstAttempt,
    Postponed,
    Over,
}

#[derive(Clone, Debug)]
pub struct Wanted(Arc<Preparation>);

#[derive(Debug)]
struct Preparation {
    stage: Sender<Stage>,
    task: Mutex<Option<AbortHandle>>,
}

impl Drop for Preparation {
    fn drop(&mut self) {
        if let Some(task) = locked(&self.task).take() {
            task.abort();
        }
    }
}

pub(super) enum Found {
    Ready(Mapped),
    Absent,
    NoPlace,
}

#[derive(Default)]
pub(super) struct Preparations(Mutex<HashMap<Hash, Weak<Preparation>>>);

impl Preparations {
    fn wanted(&self, package: Hash) -> Wanted {
        let mut all = locked(&self.0);
        if let Some(known) = all.get(&package).and_then(Weak::upgrade) {
            return Wanted(known);
        }
        all.retain(|_, one| one.strong_count() > 0);
        let new = Arc::new(Preparation {
            stage: watch::channel(Stage::NotBegun).0,
            task: Mutex::default(),
        });
        all.insert(package, Arc::downgrade(&new));
        Wanted(new)
    }
}

pub(super) struct Work {
    pub(super) subject: Subject,
    pub(super) package: Bytes,
    pub(super) has_place: bool,
}

pub(super) fn turns() -> Semaphore {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    Semaphore::new(if cores < ENOUGH_CORES_FOR_TWO { 1 } else { 2 })
}

pub(super) fn not_now() -> Error {
    Error::NotNow(NOT_READY.to_owned())
}

impl Shelf {
    pub(crate) fn start(&self) -> Instant {
        Instant::now() + self.apps.waits.start
    }

    pub(crate) fn wanted(&self, package: &[u8]) -> Wanted {
        self.preparations.wanted(blake3::hash(package))
    }

    pub(crate) fn ended(&self) -> u64 {
        let forgotten = self.refused.forget_old();
        self.ended.fetch_add(forgotten, Ordering::Relaxed) + forgotten
    }

    pub(super) fn harmless(&self, package: Hash) {
        locked(&self.harmless).insert(package);
    }

    pub(super) fn is_harmless(&self, package: &Hash) -> bool {
        locked(&self.harmless).contains(package)
    }

    pub(super) async fn prepared(
        self: &Arc<Self>,
        work: Work,
        until: Option<Instant>,
    ) -> Result<(), Error> {
        let package = work.subject.package;
        let wanted = self.preparations.wanted(package);
        let is_new = self.begin(&wanted, work);
        let mut stage = wanted.0.stage.subscribe();
        match until {
            None => drop(stage.wait_for(|now| *now != Stage::FirstAttempt).await),
            Some(until) if is_new => {
                drop(timeout_at(until, stage.wait_for(|now| *now == Stage::Over)).await);
            }
            Some(_) => {}
        }
        self.refused.require_absent(&package)?;
        if *stage.borrow() == Stage::Over {
            Ok(())
        } else {
            Err(not_now())
        }
    }

    fn begin(self: &Arc<Self>, wanted: &Wanted, work: Work) -> bool {
        let mut task = locked(&wanted.0.task);
        if matches!(
            *wanted.0.stage.borrow(),
            Stage::FirstAttempt | Stage::Postponed
        ) {
            return false;
        }
        wanted.0.stage.send_replace(Stage::FirstAttempt);
        let running = Running {
            shelf: Arc::downgrade(self),
            preparation: Arc::downgrade(&wanted.0),
        };
        let pause = self.apps.waits.pause;
        *task = Some(tokio::spawn(running.until_over(work, pause)).abort_handle());
        true
    }

    async fn attempt(self: &Arc<Self>, work: &Work) -> bool {
        let Ok(_turn) = self.turns.acquire().await else {
            return true;
        };
        let apps = &self.apps;
        let limit = apps.waits.attempt;
        match child::compile(&apps.compiler, &work.package, self.identity, limit).await {
            Ended::Done(code) => self.keep(work, code).await,
            Ended::Refused(reason) => self.refuse(&work.subject, reason),
            Ended::Unable(reason) => self.leave_to_the_server(&work.subject, reason),
            Ended::NotNow => {
                let file = self.name(&work.subject);
                tracing::warn!(%file, "an app was not compiled in time, it is tried again later");
                return false;
            }
        }
        true
    }

    async fn keep(self: &Arc<Self>, work: &Work, code: Vec<u8>) {
        let has_place = work.has_place && !self.is_off.load(Ordering::Relaxed);
        if !has_place || !self.save(work.subject, code).await {
            self.harmless(work.subject.package);
        }
    }

    fn refuse(&self, subject: &Subject, reason: String) {
        tracing::warn!(file = %self.name(subject), %reason, "an app is refused");
        self.refused
            .remember(subject.package, reason, self.apps.waits.refusal);
    }

    fn give_up(&self, subject: &Subject) {
        tracing::warn!(file = %self.name(subject), "an app could not be prepared, the server stops trying");
        self.refused.remember_for_good(subject.package, GIVEN_UP);
    }

    fn leave_to_the_server(&self, subject: &Subject, reason: String) {
        tracing::warn!(file = %self.name(subject), %reason, "an app is compiled inside the server");
        self.note(reason);
        self.harmless(subject.package);
    }
}

struct Running {
    shelf: Weak<Shelf>,
    preparation: Weak<Preparation>,
}

impl Running {
    async fn until_over(self, work: Work, first_pause: Duration) {
        let mut pause = first_pause;
        for attempt in 1..=ATTEMPTS {
            let Some(shelf) = self.shelf.upgrade() else {
                return;
            };
            if shelf.attempt(&work).await {
                return;
            }
            if attempt == ATTEMPTS {
                shelf.give_up(&work.subject);
                return;
            }
            drop(shelf);
            self.tell(Stage::Postponed);
            tokio::time::sleep(pause).await;
            pause = pause.saturating_mul(2);
        }
    }

    fn tell(&self, stage: Stage) {
        if let Some(preparation) = self.preparation.upgrade() {
            preparation.stage.send_replace(stage);
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(shelf) = self.shelf.upgrade() {
            shelf.ended.fetch_add(1, Ordering::Relaxed);
        }
        self.tell(Stage::Over);
    }
}
