use acloud_base::Result;
use bytes::Bytes;
use futures_util::Stream;

use super::reservation::{Reservation, Sending};
use super::{Space, Uploads};
use crate::blobs::{StoredBlob, StreamError, Tap};

const SMALL: i64 = 1024 * 1024;

impl Space {
    fn is_small(self) -> bool {
        self.declared
            .is_some_and(|size| (0..=SMALL).contains(&size))
    }
}

impl Uploads {
    pub async fn put_whole<S, E, T>(
        &self,
        person: i64,
        body: S,
        space: Space,
        tap: T,
    ) -> Result<(StoredBlob, T)>
    where
        S: Stream<Item = std::result::Result<Bytes, E>> + Send,
        E: Into<StreamError>,
        T: Tap,
    {
        let blobs = self.blobs.sent_by(person);
        let limit = match space.limit {
            Some(limit) if !space.is_small() => limit,
            limit => return blobs.store(body, limit, tap).await,
        };
        let sending = Sending::Whole { person };
        let mut reservation = Reservation::open(&self.db, sending, limit, space.declared).await?;
        let counted = reservation.counting(body);
        let stored = blobs.store(counted, Some(limit), tap).await;
        let refused = reservation.refused();
        reservation.give_back().await;
        refused?;
        stored
    }
}
