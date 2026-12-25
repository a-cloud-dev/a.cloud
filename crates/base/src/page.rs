use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor(pub String);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum From {
    #[default]
    Start,
    After(Cursor),
    Showing(i64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub from: From,
    pub limit: u16,
}

impl Ask {
    pub const fn first(limit: u16) -> Self {
        Self {
            from: From::Start,
            limit,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub next: Option<Cursor>,
}

impl<T> Page<T> {
    pub fn only(self) -> Result<T> {
        self.items.into_iter().next().ok_or(Error::NotFound)
    }
}
