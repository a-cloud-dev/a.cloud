use acloud_base::Result;
use async_trait::async_trait;
use sqlx::PgConnection;

pub type Turn = Box<dyn Send>;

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
    async fn open(&self, c: &mut PgConnection, user: i64, at: i64) -> Result<()>;
    async fn turn(&self, owners: &[i64]) -> Turn;
    async fn hand_over(
        &self,
        c: &mut PgConnection,
        from: i64,
        to: Destination,
        label: &str,
    ) -> Result<Handed>;
    async fn require_folders(&self, user: i64, folders: &[i64]) -> Result<()>;
}
