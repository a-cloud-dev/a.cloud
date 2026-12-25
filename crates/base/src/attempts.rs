use std::time::Duration;

use crate::{Db, Result, unmoved};

#[derive(Clone, Copy, Debug)]
pub struct Attempt<'a> {
    pub key: &'a str,
    pub limit: u32,
    pub window: Duration,
}

pub async fn attempt(db: &Db, attempt: &Attempt<'_>) -> Result<()> {
    unmoved((db, attempt))
}

pub async fn forgive(db: &Db, key: &str) -> Result<()> {
    unmoved((db, key))
}
