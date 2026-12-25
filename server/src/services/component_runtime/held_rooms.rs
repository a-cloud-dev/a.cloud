use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use acloud_core::capabilities::{Capabilities, HeldRoom, LiveRooms, RoomStanding};
use acloud_core::plugins::{Proof, Standing};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{Notify, mpsc};
use tokio::task::JoinHandle;
use tokio::time::sleep;

use super::work::contained;

pub(crate) const ASKED_AGAIN_AFTER: Duration = Duration::from_secs(1);
const SETTLING: Duration = Duration::from_millis(100);

pub(crate) struct Decided {
    pub(crate) member: String,
    pub(crate) standing: Option<RoomStanding>,
}

struct Seat {
    member: String,
    room: HeldRoom,
    told: RoomStanding,
    verdicts: mpsc::UnboundedSender<Decided>,
}

impl Seat {
    fn tell(&self, standing: Option<RoomStanding>) {
        let _ = self.verdicts.send(Decided {
            member: self.member.clone(),
            standing,
        });
    }
}

#[derive(Default)]
struct Seats {
    last: u64,
    taken: HashMap<u64, Seat>,
}

#[derive(Default)]
struct House {
    seats: Mutex<Seats>,
    entered: Notify,
    changed: Notify,
}

impl House {
    fn seats(&self) -> std::sync::MutexGuard<'_, Seats> {
        self.seats.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn held(&self) -> (Vec<u64>, Vec<HeldRoom>) {
        let seats = self.seats();
        let of = |(number, seat): (&u64, &Seat)| (*number, seat.room.clone());
        seats.taken.iter().map(of).unzip()
    }

    async fn someone(&self) {
        loop {
            let entered = self.entered.notified();
            if !self.seats().taken.is_empty() {
                return;
            }
            entered.await;
        }
    }

    fn tell(&self, numbers: &[u64], found: Vec<Option<RoomStanding>>) {
        let mut seats = self.seats();
        for (number, standing) in numbers.iter().zip(found) {
            let Some(seat) = seats.taken.get_mut(number) else {
                continue;
            };
            match standing {
                Some(standing) if standing == seat.told => {}
                Some(standing) => {
                    seat.tell(Some(standing.clone()));
                    seat.told = standing;
                }
                None => {
                    seat.tell(None);
                    seats.taken.remove(number);
                }
            }
        }
    }

    fn close(&self) {
        for (_, seat) in self.seats().taken.drain() {
            seat.tell(None);
        }
    }
}

pub(crate) struct Place {
    house: Arc<House>,
    number: u64,
}

impl Drop for Place {
    fn drop(&mut self) {
        self.house.seats().taken.remove(&self.number);
    }
}

pub(super) struct HeldRooms {
    house: Arc<House>,
    tasks: [JoinHandle<()>; 2],
}

impl Drop for HeldRooms {
    fn drop(&mut self) {
        self.tasks.iter().for_each(JoinHandle::abort);
        self.house.close();
    }
}

impl HeldRooms {
    pub(super) fn new(capabilities: Capabilities, rooms: LiveRooms) -> Self {
        let house = Arc::new(House::default());
        let tasks = [
            tokio::spawn(watch(Arc::clone(&house), capabilities)),
            tokio::spawn(listen(Arc::clone(&house), rooms)),
        ];
        Self { house, tasks }
    }

    pub(super) fn hold(
        &self,
        (member, room): (&str, HeldRoom),
        told: RoomStanding,
        verdicts: mpsc::UnboundedSender<Decided>,
    ) -> Place {
        let number = {
            let mut seats = self.house.seats();
            seats.last += 1;
            let number = seats.last;
            let seat = Seat {
                member: member.to_owned(),
                room,
                told,
                verdicts,
            };
            seats.taken.insert(number, seat);
            number
        };
        self.house.entered.notify_one();
        Place {
            house: Arc::clone(&self.house),
            number,
        }
    }
}

async fn listen(house: Arc<House>, rooms: LiveRooms) {
    loop {
        match rooms.follow_rights().await {
            Ok(mut changes) => {
                while !matches!(changes.recv().await, Err(RecvError::Closed)) {
                    house.changed.notify_one();
                }
            }
            Err(error) => tracing::warn!(%error, "changes of rooms are not heard, only asked for"),
        }
        sleep(ASKED_AGAIN_AFTER).await;
    }
}

async fn watch(house: Arc<House>, capabilities: Capabilities) {
    loop {
        house.someone().await;
        let mut standing = Proof::default().standing();
        while ask(&house, &capabilities, &mut standing).await {
            tokio::select! {
                () = sleep(ASKED_AGAIN_AFTER) => {}
                () = house.changed.notified() => sleep(SETTLING).await,
            }
        }
    }
}

async fn ask(house: &House, capabilities: &Capabilities, standing: &mut Standing) -> bool {
    let (numbers, held) = house.held();
    if held.is_empty() {
        return false;
    }
    let question = || async {
        contained(capabilities.rooms_standing(&held))
            .await?
            .map_err(|error| error.to_string())
    };
    match standing.confirm(question).await {
        Some(found) => house.tell(&numbers, found),
        None => house.close(),
    }
    true
}
