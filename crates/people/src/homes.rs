use acloud_base::{Result, Tx};
use async_trait::async_trait;

#[derive(Clone, Copy, Debug)]
pub struct Destination {
    pub owner: i64,
    pub folder: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct Handed {
    pub nodes: i64,
    pub bytes: i64,
}

#[async_trait]
pub trait Homes: Send + Sync {
    async fn open(&self, tx: &mut Tx, account: i64) -> Result<()>;
    async fn hand_over(
        &self,
        tx: &mut Tx,
        from: i64,
        to: Destination,
        name: &str,
    ) -> Result<Handed>;
    async fn close(&self, tx: &mut Tx, account: i64) -> Result<()>;
    async fn clear(&self, tx: &mut Tx, account: i64, most: i64) -> Result<bool>;
    async fn require_folders(&self, user: i64, folders: &[i64]) -> Result<()>;
}
