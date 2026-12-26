use std::sync::{Arc, Mutex, PoisonError};

use acloud_core::capabilities::{HeldRoom, HeldStream, RoomStanding};
use tokio::sync::{OwnedSemaphorePermit, mpsc};
use tokio_util::sync::CancellationToken;

use super::house::{Decided, Ending, House, Lodging, Place, Stay};
use super::people::Turn;

const HOUSES: usize = 12;
pub(super) const PER_QUESTION: usize = 1_000;
const BEFORE_THE_NEXT_OPENS: usize = 100;

#[derive(Clone)]
pub(super) struct Street(Arc<[Arc<House>]>);

impl Default for Street {
    fn default() -> Self {
        Self((0..HOUSES).map(|_| Arc::default()).collect())
    }
}

impl Street {
    pub(super) fn houses(&self) -> impl Iterator<Item = &Arc<House>> {
        self.0.iter()
    }

    fn lightest(&self) -> &Arc<House> {
        let lightest = self.houses().min_by_key(|house| house.load());
        lightest.unwrap_or(&self.0[0])
    }

    fn for_a_stream(&self) -> &Arc<House> {
        let mut houses = self.houses();
        let quiet = houses.find(|house| house.load() < BEFORE_THE_NEXT_OPENS);
        quiet.unwrap_or_else(|| self.lightest())
    }

    pub(super) fn open(
        &self,
        stream: HeldStream,
        verdicts: mpsc::UnboundedSender<Decided>,
        turn: Turn,
    ) -> StreamPlace {
        let ending = Ending::default();
        let stay = Stay::new(stream.clone(), verdicts.clone(), ending.clone());
        let first = self.for_a_stream().take_in(stay);
        StreamPlace {
            over: ending.over.clone(),
            street: self.clone(),
            lodgings: Mutex::new(vec![first]),
            stream,
            verdicts,
            ending,
            _turn: turn,
        }
    }
}

pub(crate) struct StreamPlace {
    pub(crate) over: CancellationToken,
    street: Street,
    lodgings: Mutex<Vec<Lodging>>,
    stream: HeldStream,
    verdicts: mpsc::UnboundedSender<Decided>,
    ending: Ending,
    _turn: Turn,
}

impl StreamPlace {
    pub(crate) fn is_refused(&self) -> bool {
        self.ending.is_refused()
    }

    pub(super) fn seat(
        &self,
        room: (&str, HeldRoom),
        told: RoomStanding,
        permit: OwnedSemaphorePermit,
    ) -> Place {
        let mut lodgings = self.lodgings.lock().unwrap_or_else(PoisonError::into_inner);
        let own = lodgings.iter().position(Lodging::has_room);
        let index = own.unwrap_or_else(|| {
            let house = self.street.lightest();
            let known = lodgings.iter().position(|one| one.is_in(house));
            known.unwrap_or_else(|| {
                let (stream, verdicts) = (self.stream.clone(), self.verdicts.clone());
                lodgings.push(house.take_in(Stay::new(stream, verdicts, self.ending.clone())));
                lodgings.len() - 1
            })
        });
        lodgings[index].seat(room, told, (self.over.child_token(), permit))
    }
}
