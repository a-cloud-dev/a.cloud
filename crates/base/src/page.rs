use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor(pub String);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Start,
    After(Cursor),
    Showing(i64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub from: Place,
    pub limit: u16,
    pub has_total: bool,
}

impl Ask {
    pub const fn first(limit: u16) -> Self {
        Self {
            from: Place::Start,
            limit,
            has_total: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next: Option<Cursor>,
    pub total: Option<i64>,
}

pub fn only<T>(found: Vec<T>) -> Result<T> {
    found.into_iter().next().ok_or(Error::NotFound)
}
