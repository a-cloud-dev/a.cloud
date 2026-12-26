use std::{
    collections::HashMap,
    sync::{Arc, Weak, atomic::Ordering},
    time::Duration,
};

use blake3::Hash;
use bytes::Bytes;
use tokio::{
    sync::watch::{self, Receiver, Sender},
    time::{Instant, timeout_at},
};

use super::{Mapped, Shelf, child, locked, sealed::Subject};
use crate::{error::Error, helper::Ended};

const LONGEST_PAUSE: Duration = Duration::from_hours(1);
const NOT_READY: &str = "the app is still being prepared, the server goes on with it by itself";

#[derive(Clone, Copy, Debug)]
pub struct Waits {
    pub attempt: Duration,
    pub pause: Duration,
    pub start: Duration,
}

impl Default for Waits {
    fn default() -> Self {
        Self {
            attempt: Duration::from_mins(10),
            pause: Duration::from_mins(1),
            start: Duration::from_secs(30),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    FirstAttempt,
    Postponed,
    Over,
}

pub(super) enum Found {
    Ready(Mapped),
    Absent,
    NoPlace,
}

pub(super) type Preparations = HashMap<Hash, Receiver<Stage>>;

pub(super) struct Work {
    pub(super) subject: Subject,
    pub(super) package: Bytes,
    pub(super) has_place: bool,
}

impl Shelf {
    pub(crate) fn start(&self) -> Instant {
        Instant::now() + self.apps.waits.start
    }

    pub(crate) fn ended(&self) -> u64 {
        self.ended.load(Ordering::Relaxed)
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
        let (mut stage, is_new) = self.join_or_begin(work);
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
            Err(Error::NotNow(NOT_READY.to_owned()))
        }
    }

    fn join_or_begin(self: &Arc<Self>, work: Work) -> (Receiver<Stage>, bool) {
        let package = work.subject.package;
        let mut preparations = locked(&self.preparations);
        if let Some(running) = preparations.get(&package) {
            return (running.clone(), false);
        }
        let (tell, stage) = watch::channel(Stage::FirstAttempt);
        preparations.insert(package, stage.clone());
        let preparation = Preparation {
            shelf: Arc::downgrade(self),
            package,
            tell,
        };
        tokio::spawn(preparation.run(work, self.apps.waits.pause));
        (stage, true)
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
        self.refused.remember(subject.package, reason);
    }

    fn leave_to_the_server(&self, subject: &Subject, reason: String) {
        tracing::warn!(file = %self.name(subject), %reason, "an app is compiled inside the server");
        self.note(reason);
        self.harmless(subject.package);
    }
}

struct Preparation {
    shelf: Weak<Shelf>,
    package: Hash,
    tell: Sender<Stage>,
}

impl Preparation {
    async fn run(self, work: Work, first_pause: Duration) {
        let mut pause = first_pause;
        while let Some(shelf) = self.shelf.upgrade() {
            if shelf.attempt(&work).await {
                return;
            }
            drop(shelf);
            self.tell.send_replace(Stage::Postponed);
            tokio::time::sleep(pause).await;
            pause = pause.saturating_mul(2).min(LONGEST_PAUSE);
        }
    }
}

impl Drop for Preparation {
    fn drop(&mut self) {
        if let Some(shelf) = self.shelf.upgrade() {
            locked(&shelf.preparations).remove(&self.package);
            shelf.ended.fetch_add(1, Ordering::Relaxed);
        }
        self.tell.send_replace(Stage::Over);
    }
}
