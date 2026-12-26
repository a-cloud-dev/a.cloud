use acloud_base::{Result, Tx};

use crate::unmoved;

#[derive(Clone, Copy, Debug)]
pub struct Handover<'a> {
    pub from: i64,
    pub to: i64,
    pub folder: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    pub folder: i64,
    pub bytes: i64,
}

pub async fn open(tx: &mut Tx, account: i64) -> Result<i64> {
    unmoved((tx, account))
}

pub async fn hand_over(tx: &mut Tx, handover: &Handover<'_>) -> Result<Moved> {
    unmoved((tx, handover))
}
