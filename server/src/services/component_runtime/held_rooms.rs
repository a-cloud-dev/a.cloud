mod house;

use std::sync::Arc;
use std::time::Duration;

use acloud_core::capabilities::{
    Capabilities, HeldRoom, HeldStream, LiveRooms, RoomStanding, StreamStanding,
};
use acloud_core::plugins::{Proof, Standing};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{Semaphore, mpsc};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep};

use self::house::House;
use super::work::contained;

pub(crate) use self::house::{Decided, Place, StreamPlace};

const ASKED_AGAIN_AFTER: Duration = Duration::from_secs(1);
const SETTLING: Duration = Duration::from_millis(100);
const ROOMS_PER_SERVER: usize = 8_000;
const PER_QUESTION: usize = 1_000;
const QUESTIONS_AT_ONCE: usize = 2;

type Found = Result<Vec<Option<StreamStanding>>, String>;

pub(super) struct HeldRooms {
    houses: Vec<Arc<House>>,
    free: Arc<Semaphore>,
    tasks: Vec<JoinHandle<()>>,
}

impl Drop for HeldRooms {
    fn drop(&mut self) {
        self.tasks.iter().for_each(JoinHandle::abort);
        self.houses.iter().for_each(|house| house.close());
    }
}

impl HeldRooms {
    pub(super) fn new(capabilities: &Capabilities, rooms: LiveRooms) -> Self {
        let houses: Vec<Arc<House>> = (0..ROOMS_PER_SERVER / PER_QUESTION)
            .map(|_| Arc::default())
            .collect();
        let turns = Arc::new(Semaphore::new(QUESTIONS_AT_ONCE));
        let watching = houses.iter().map(|house| {
            let (capabilities, turns) = (capabilities.clone(), Arc::clone(&turns));
            let question = move |held| standing_of(capabilities.clone(), Arc::clone(&turns), held);
            tokio::spawn(watch(Arc::clone(house), question))
        });
        let mut tasks: Vec<_> = watching.collect();
        tasks.push(tokio::spawn(listen(houses.clone(), rooms)));
        Self {
            houses,
            free: Arc::new(Semaphore::new(ROOMS_PER_SERVER)),
            tasks,
        }
    }

    pub(super) fn open(
        &self,
        stream: HeldStream,
        verdicts: mpsc::UnboundedSender<Decided>,
    ) -> Option<StreamPlace> {
        let has_room = self.houses.iter().find(|house| house.load() < PER_QUESTION);
        let house = has_room.or_else(|| self.houses.iter().min_by_key(|house| house.load()))?;
        Some(house.open(stream, verdicts))
    }

    pub(super) fn seat(
        &self,
        stream: &StreamPlace,
        room: (&str, HeldRoom),
        told: RoomStanding,
    ) -> Option<Place> {
        let permit = Arc::clone(&self.free).try_acquire_owned().ok()?;
        Some(stream.seat(room, told, permit))
    }
}

async fn standing_of(
    capabilities: Capabilities,
    turns: Arc<Semaphore>,
    held: Vec<HeldStream>,
) -> Found {
    let _turn = turns.acquire().await.map_err(|error| error.to_string())?;
    contained(capabilities.streams_standing(&held))
        .await?
        .map_err(|error| error.to_string())
}

async fn listen(houses: Vec<Arc<House>>, rooms: LiveRooms) {
    loop {
        match rooms.follow_rights().await {
            Ok(mut changes) => {
                while !matches!(changes.recv().await, Err(RecvError::Closed)) {
                    houses.iter().for_each(|house| house.changed.notify_one());
                }
            }
            Err(error) => tracing::warn!(%error, "changes of rooms are not heard, only asked for"),
        }
        sleep(ASKED_AGAIN_AFTER).await;
    }
}

async fn watch<F>(house: Arc<House>, question: impl Fn(Vec<HeldStream>) -> F)
where
    F: Future<Output = Found>,
{
    loop {
        house.someone().await;
        let mut standing = Proof::default().standing();
        loop {
            let asked = Instant::now();
            if !ask(&house, &question, &mut standing).await {
                break;
            }
            let rest = ASKED_AGAIN_AFTER.saturating_sub(asked.elapsed());
            tokio::select! {
                () = sleep(rest.max(SETTLING)) => {}
                () = house.changed.notified() => sleep(SETTLING).await,
            }
        }
    }
}

async fn ask<F>(
    house: &House,
    question: impl Fn(Vec<HeldStream>) -> F,
    standing: &mut Standing,
) -> bool
where
    F: Future<Output = Found>,
{
    let (asked, held) = house.held();
    if held.is_empty() {
        return false;
    }
    match standing.confirm(|| question(held.clone())).await {
        Some(found) => house.tell(&asked, found),
        None => house.close(),
    }
    true
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use acloud_core::access::Origin;
    use acloud_core::identity::SessionKey;
    use acloud_core::plugins::WITHDRAWN_WITHIN;
    use tokio::sync::Notify;

    use super::*;

    const SLOW: Duration = Duration::from_millis(1_500);

    fn stream() -> HeldStream {
        HeldStream {
            scope: "default".to_owned(),
            tenant: "default".to_owned(),
            plugin: "notes".to_owned(),
            user: 1,
            session: SessionKey::of("a session"),
            origin: Origin::default(),
            rooms: Vec::new(),
        }
    }

    #[tokio::test]
    async fn a_question_that_always_takes_long_ends_no_stream() {
        let house = Arc::new(House::default());
        let (verdicts, mut decided) = mpsc::unbounded_channel();
        let place = house.open(stream(), verdicts);
        let slowly = async |held: Vec<HeldStream>| {
            sleep(SLOW).await;
            Ok(vec![Some(Vec::new()); held.len()])
        };

        tokio::select! {
            () = watch(Arc::clone(&house), slowly) => {}
            () = sleep(4 * SLOW) => {}
        }

        assert!(decided.try_recv().is_err(), "the stream has ended");
        assert!(!place.over.is_cancelled());
    }

    async fn ended_after(answering: Duration) -> Duration {
        let house = Arc::new(House::default());
        let (verdicts, _decided) = mpsc::unbounded_channel();
        let place = house.open(stream(), verdicts);
        let (allowed, asked) = (AtomicBool::new(true), Notify::new());
        let question = async |held: Vec<HeldStream>| {
            let is_allowed = allowed.load(Ordering::SeqCst);
            asked.notify_one();
            sleep(answering).await;
            Ok(vec![is_allowed.then(Vec::new); held.len()])
        };
        let withdrawn = async {
            asked.notified().await;
            allowed.store(false, Ordering::SeqCst);
            let since = Instant::now();
            place.over.cancelled().await;
            since.elapsed()
        };
        tokio::select! {
            () = watch(Arc::clone(&house), question) => Duration::MAX,
            passed = withdrawn => passed,
        }
    }

    #[tokio::test]
    async fn a_right_withdrawn_just_after_a_slow_question_began_is_gone_in_time() {
        for answering in [Duration::from_secs(1), SLOW] {
            let passed = ended_after(answering).await;

            assert!(
                passed < WITHDRAWN_WITHIN - 2 * SETTLING,
                "{answering:?} {passed:?}"
            );
        }
    }
}
