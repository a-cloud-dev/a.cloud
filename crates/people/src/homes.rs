use acloud_base::{Result, Tx};
use async_trait::async_trait;

#[derive(Clone, Copy, Debug)]
pub struct Destination {
    pub owner: i64,
    pub folder: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub from: i64,
    pub to: i64,
    pub folder: i64,
}

#[async_trait]
pub trait Homes: Send + Sync {
    async fn open(&self, tx: &mut Tx, account: i64) -> Result<()>;
    async fn require_room(&self, tx: &mut Tx, from: i64, to: Destination) -> Result<()>;
    async fn wrap(&self, tx: &mut Tx, from: i64, name: &str) -> Result<i64>;
    async fn hand(&self, tx: &mut Tx, way: Way, most: i64) -> Result<bool>;
    async fn take_back(&self, tx: &mut Tx, account: i64, from: i64, most: i64) -> Result<bool>;
    async fn arrive(&self, tx: &mut Tx, way: Way, to: Destination, name: &str) -> Result<()>;
    async fn close(&self, tx: &mut Tx, account: i64) -> Result<()>;
    async fn clear(&self, tx: &mut Tx, account: i64, most: i64) -> Result<bool>;
    async fn require_folders(&self, user: i64, folders: &[i64]) -> Result<()>;
}
