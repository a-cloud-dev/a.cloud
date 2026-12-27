mod house;
mod people;
mod street;

use acloud_core::capabilities::authorization::streams_standing;
use std::sync::Arc;
use std::time::Duration;

use acloud_base::rights::{Proof, Standing};
use acloud_core::Cloud;
use acloud_core::capabilities::{HeldRoom, HeldStream, RoomStanding, StreamStanding};
use acloud_platform::LiveRooms;
use acloud_rights::resources::Resources;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{Semaphore, mpsc};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep};

use self::house::House;
use self::people::People;
use self::street::Street;
use super::work::contained;

pub(crate) use self::house::{Decided, Place};
pub(crate) use self::street::StreamPlace;

const ASKED_AGAIN_AFTER: Duration = Duration::from_secs(1);
const SETTLING: Duration = Duration::from_millis(100);
const ROOMS_PER_SERVER: usize = 8_000;
const QUESTIONS_AT_ONCE: usize = 2;

type Found = Result<Vec<Option<StreamStanding>>, String>;

pub(super) struct HeldRooms {
    street: Street,
    people: People,
    free: Arc<Semaphore>,
    tasks: Vec<JoinHandle<()>>,
}

impl Drop for HeldRooms {
    fn drop(&mut self) {
        self.tasks.iter().for_each(JoinHandle::abort);
        self.street.houses().for_each(|house| house.close());
    }
}

impl HeldRooms {
    pub(super) fn new(resources: &Resources, cloud: &Cloud, rooms: &LiveRooms) -> Self {
        let street = Street::default();
        let turns = Arc::new(Semaphore::new(QUESTIONS_AT_ONCE));
        let watching = street.houses().map(|house| {
            let (resources, turns) = (resources.clone(), Arc::clone(&turns));
            let question = move |held| standing_of(resources.clone(), Arc::clone(&turns), held);
            tokio::spawn(watch(Arc::clone(house), question))
        });
        let mut tasks: Vec<_> = watching.collect();
        tasks.push(tokio::spawn(listen(
            street.clone(),
            cloud.clone(),
            rooms.clone(),
        )));
        Self {
            street,
            people: People::default(),
            free: Arc::new(Semaphore::new(ROOMS_PER_SERVER)),
            tasks,
        }
    }

    pub(super) fn open(
        &self,
        stream: HeldStream,
        verdicts: mpsc::UnboundedSender<Decided>,
    ) -> Option<StreamPlace> {
        let turn = self.people.enter(stream.user)?;
        Some(self.street.open(stream, verdicts, turn))
    }

    #[cfg(feature = "testing")]
    pub(super) fn taken(&self) -> usize {
        ROOMS_PER_SERVER - self.free.available_permits()
    }

    #[cfg(feature = "testing")]
    pub(super) fn every_free_seat(&self) -> Option<tokio::sync::OwnedSemaphorePermit> {
        let free = u32::try_from(self.free.available_permits()).ok()?;
        Arc::clone(&self.free).try_acquire_many_owned(free).ok()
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

async fn standing_of(resources: Resources, turns: Arc<Semaphore>, held: Vec<HeldStream>) -> Found {
    let _turn = turns.acquire().await.map_err(|error| error.to_string())?;
    contained(streams_standing(&resources, &held))
        .await?
        .map_err(|error| error.to_string())
}

async fn listen(street: Street, cloud: Cloud, rooms: LiveRooms) {
    loop {
        let rights = rooms.follow_rights(&cloud.iam, &cloud.access);
        match rights.await {
            Ok(mut changes) => {
                while !matches!(changes.recv().await, Err(RecvError::Closed)) {
                    street.houses().for_each(|house| house.changed.notify_one());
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

    use acloud_base::rights::WITHDRAWN_WITHIN;
    use acloud_core::capabilities::RoomRights;
    use acloud_core::identity::SessionKey;
    use acloud_rights::zones::Origin;
    use tokio::sync::Notify;

    use super::house::{Ending, Stay};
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
        let ending = Ending::default();
        let _lodging = house.take_in(Stay::new(stream(), verdicts, ending.clone()));
        let slowly = async |held: Vec<HeldStream>| {
            sleep(SLOW).await;
            Ok(vec![Some(Vec::new()); held.len()])
        };

        tokio::select! {
            () = watch(Arc::clone(&house), slowly) => {}
            () = sleep(4 * SLOW) => {}
        }

        assert!(decided.try_recv().is_err(), "the stream has ended");
        assert!(!ending.over.is_cancelled());
    }

    async fn ended_after(answering: Duration) -> Duration {
        let house = Arc::new(House::default());
        let (verdicts, _decided) = mpsc::unbounded_channel();
        let ending = Ending::default();
        let _lodging = house.take_in(Stay::new(stream(), verdicts, ending.clone()));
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
            ending.over.cancelled().await;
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

    #[tokio::test]
    async fn a_stream_that_could_not_be_asked_about_is_not_refused() {
        let house = Arc::new(House::default());
        let (verdicts, _decided) = mpsc::unbounded_channel();
        let ending = Ending::default();
        let _lodging = house.take_in(Stay::new(stream(), verdicts, ending.clone()));
        let failing = async |_: Vec<HeldStream>| Err("no database".to_owned());

        tokio::select! {
            () = watch(Arc::clone(&house), failing) => {}
            () = ending.over.cancelled() => {}
        }

        assert!(!ending.is_refused());
    }

    #[test]
    fn rooms_joined_long_after_the_streams_opened_spread_over_the_questions() {
        let (street, people) = (Street::default(), People::default());
        let free = Arc::new(Semaphore::new(ROOMS_PER_SERVER));
        let (verdicts, _decided) = mpsc::unbounded_channel();
        let open = |user: i64| {
            let stream = HeldStream { user, ..stream() };
            let turn = people.enter(user).expect("a turn");
            street.open(stream, verdicts.clone(), turn)
        };
        let streams: Vec<StreamPlace> = (0..1_000).map(open).collect();
        let mut places = Vec::new();
        for number in 0..ROOMS_PER_SERVER {
            let permit = Arc::clone(&free).try_acquire_owned().expect("a seat");
            let told = RoomStanding {
                version: String::new(),
                rights: RoomRights::default(),
            };
            let room = HeldRoom {
                kind: "note".to_owned(),
                id: number.to_string(),
            };
            places.push(streams[number % 1_000].seat(("one", room), told, permit));
        }

        let asked = || street.houses().map(|house| house.held().1);
        let rooms = |part: &Vec<HeldStream>| part.iter().map(|one| one.rooms.len()).sum::<usize>();
        let largest = asked().map(|part| part.len() + rooms(&part)).max();

        assert_eq!(
            asked().map(|part| rooms(&part)).sum::<usize>(),
            places.len()
        );
        assert!(largest <= Some(street::PER_QUESTION + 1), "{largest:?}");
        drop((places, streams));
        assert!(street.houses().all(|house| house.load() == 0));
    }
}
