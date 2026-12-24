use std::error::Error as StdError;
use std::io::{self, ErrorKind};

use bytes::Bytes;
use futures_util::{Stream, StreamExt};

use crate::Error;

type Boxed = Box<dyn StdError + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BrokenBody {
    #[error("the body stopped arriving")]
    TimedOut,
    #[error("the body ended early")]
    CutShort,
}

impl BrokenBody {
    fn of(error: &(dyn StdError + 'static)) -> Self {
        let timed_out = std::iter::successors(Some(error), |&error| error.source())
            .filter_map(|cause| cause.downcast_ref::<io::Error>())
            .any(|cause| cause.kind() == ErrorKind::TimedOut);

        if timed_out {
            Self::TimedOut
        } else {
            Self::CutShort
        }
    }
}

pub fn client_body<S, E>(chunks: S) -> impl Stream<Item = Result<Bytes, BrokenBody>>
where
    S: Stream<Item = Result<Bytes, E>>,
    E: Into<Boxed>,
{
    chunks.map(|chunk| chunk.map_err(|error| BrokenBody::of(&*error.into())))
}

pub(crate) fn read_failure(error: Boxed) -> Error {
    match error.downcast::<BrokenBody>() {
        Ok(broken) => Error::Body(*broken),
        Err(other) => io::Error::other(other).into(),
    }
}
