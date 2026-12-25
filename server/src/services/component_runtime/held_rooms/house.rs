use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use acloud_core::capabilities::{HeldRoom, HeldStream, RoomStanding, StreamStanding};
use tokio::sync::{Notify, OwnedSemaphorePermit, mpsc};
use tokio_util::sync::CancellationToken;

pub(crate) struct Decided {
    pub(crate) member: String,
    pub(crate) standing: Option<RoomStanding>,
}

struct Seat {
    member: String,
    room: HeldRoom,
    told: RoomStanding,
    over: CancellationToken,
}

struct Stay {
    stream: HeldStream,
    seats: BTreeMap<u64, Seat>,
    verdicts: mpsc::UnboundedSender<Decided>,
    over: CancellationToken,
}

impl Stay {
    fn held(&self) -> HeldStream {
        HeldStream {
            rooms: self.seats.values().map(|seat| seat.room.clone()).collect(),
            ..self.stream.clone()
        }
    }

    fn tell(&self, member: &str, standing: Option<RoomStanding>) {
        let _ = self.verdicts.send(Decided {
            member: member.to_owned(),
            standing,
        });
    }

    fn settle(&mut self, seats: &[u64], found: StreamStanding) {
        for (number, standing) in seats.iter().zip(found) {
            let Some(mut seat) = self.seats.remove(number) else {
                continue;
            };
            let Some(standing) = standing else {
                seat.over.cancel();
                self.tell(&seat.member, None);
                continue;
            };
            if standing != seat.told {
                self.tell(&seat.member, Some(standing.clone()));
                seat.told = standing;
            }
            self.seats.insert(*number, seat);
        }
    }
}

#[derive(Default)]
struct Stays {
    last: u64,
    open: HashMap<u64, Stay>,
}

impl Stays {
    fn next(&mut self) -> u64 {
        self.last += 1;
        self.last
    }
}

pub(super) struct Asked {
    number: u64,
    seats: Vec<u64>,
}

#[derive(Default)]
pub(super) struct House {
    stays: Mutex<Stays>,
    entered: Notify,
    pub(super) changed: Notify,
}

impl House {
    fn stays(&self) -> MutexGuard<'_, Stays> {
        self.stays.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn load(&self) -> usize {
        let stays = self.stays();
        stays.open.values().map(|stay| 1 + stay.seats.len()).sum()
    }

    pub(super) fn held(&self) -> (Vec<Asked>, Vec<HeldStream>) {
        let stays = self.stays();
        let of = |(number, stay): (&u64, &Stay)| {
            let seats = stay.seats.keys().copied().collect();
            let asked = Asked {
                number: *number,
                seats,
            };
            (asked, stay.held())
        };
        stays.open.iter().map(of).unzip()
    }

    pub(super) async fn someone(&self) {
        loop {
            let entered = self.entered.notified();
            if !self.stays().open.is_empty() {
                return;
            }
            entered.await;
        }
    }

    pub(super) fn tell(&self, asked: &[Asked], found: Vec<Option<StreamStanding>>) {
        let mut stays = self.stays();
        for (asked, standing) in asked.iter().zip(found) {
            match standing {
                Some(rooms) => {
                    if let Some(stay) = stays.open.get_mut(&asked.number) {
                        stay.settle(&asked.seats, rooms);
                    }
                }
                None => {
                    if let Some(stay) = stays.open.remove(&asked.number) {
                        stay.over.cancel();
                    }
                }
            }
        }
    }

    pub(super) fn close(&self) {
        for (_, stay) in self.stays().open.drain() {
            stay.over.cancel();
        }
    }

    pub(super) fn open(
        self: &Arc<Self>,
        stream: HeldStream,
        verdicts: mpsc::UnboundedSender<Decided>,
    ) -> StreamPlace {
        let over = CancellationToken::new();
        let stay = Stay {
            stream,
            seats: BTreeMap::new(),
            verdicts,
            over: over.clone(),
        };
        let number = {
            let mut stays = self.stays();
            let number = stays.next();
            stays.open.insert(number, stay);
            number
        };
        self.entered.notify_one();
        StreamPlace {
            house: Arc::clone(self),
            number,
            over,
        }
    }
}

pub(crate) struct StreamPlace {
    house: Arc<House>,
    number: u64,
    pub(crate) over: CancellationToken,
}

impl StreamPlace {
    pub(super) fn seat(
        &self,
        (member, room): (&str, HeldRoom),
        told: RoomStanding,
        permit: OwnedSemaphorePermit,
    ) -> Place {
        let over = self.over.child_token();
        let mut stays = self.house.stays();
        let number = stays.next();
        if let Some(stay) = stays.open.get_mut(&self.number) {
            let seat = Seat {
                member: member.to_owned(),
                room,
                told,
                over: over.clone(),
            };
            stay.seats.insert(number, seat);
        }
        Place {
            house: Arc::clone(&self.house),
            stream: self.number,
            number,
            over,
            _permit: permit,
        }
    }
}

impl Drop for StreamPlace {
    fn drop(&mut self) {
        self.house.stays().open.remove(&self.number);
    }
}

pub(crate) struct Place {
    house: Arc<House>,
    stream: u64,
    number: u64,
    pub(crate) over: CancellationToken,
    _permit: OwnedSemaphorePermit,
}

impl Drop for Place {
    fn drop(&mut self) {
        if let Some(stay) = self.house.stays().open.get_mut(&self.stream) {
            stay.seats.remove(&self.number);
        }
    }
}
