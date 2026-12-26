use std::time::Duration;

use crate::{Kind, Sources};

const LONGER_BUDGET: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Instant,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Patience {
    Usual,
    Longer,
}

impl Patience {
    #[must_use]
    pub const fn or_longer(self, usual: Duration) -> Duration {
        match self {
            Self::Usual => usual,
            Self::Longer => LONGER_BUDGET,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Among<'a> {
    pub kinds: &'a [Kind],
    pub closed: &'a [(Kind, String)],
}

impl Among<'static> {
    pub const EVERYTHING: Self = Self::of(&Kind::ALL);
}

impl<'a> Among<'a> {
    pub const fn of(kinds: &'a [Kind]) -> Self {
        Self { kinds, closed: &[] }
    }

    pub(crate) fn is_open(&self, kind: Kind, path: &str) -> bool {
        let is_below = |(of, closed): &(Kind, String)| *of == kind && path.starts_with(closed);
        !self.closed.iter().any(is_below)
    }
}

#[derive(Clone, Debug)]
pub struct Query {
    pub text: String,
    pub mode: Mode,
    pub patience: Patience,
    pub kinds: Vec<Kind>,
    pub limit: usize,
    pub offset: usize,
    pub after: Option<i64>,
    pub before: Option<i64>,
    pub within: Option<String>,
    pub now: i64,
}

impl Query {
    pub(crate) fn kinds_among(
        &self,
        among: &[Kind],
        typed: &[Kind],
        sources: &Sources,
    ) -> Vec<Kind> {
        let is_asked = |asked: &[Kind], kind| asked.is_empty() || asked.contains(&kind);
        Kind::ALL
            .into_iter()
            .filter(|kind| among.contains(kind) && sources.of(*kind).is_some())
            .filter(|kind| is_asked(&self.kinds, *kind) && is_asked(typed, *kind))
            .collect()
    }
}
