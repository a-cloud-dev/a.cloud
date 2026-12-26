use acloud_base::{Result, Tx};
use sqlx::PgConnection;

use crate::{Permissions, Usage, unmoved};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamFolder {
    pub id: i64,
    pub name: String,
    pub node_id: i64,
    pub account_id: i64,
    pub usage: Usage,
    pub created_at: i64,
    pub deleted_at: Option<i64>,
    pub groups: Vec<TeamGroup>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamGroup {
    pub group_id: i64,
    pub name: String,
    pub permissions: Permissions,
}

#[derive(Clone, Copy, Debug)]
pub enum Change<'a> {
    Name(&'a str),
    Quota(Option<i64>),
    Group(i64, Option<Permissions>),
    Deleted(bool),
}

pub async fn list(c: &mut PgConnection) -> Result<Vec<TeamFolder>> {
    unmoved(c)
}

pub async fn create(tx: &mut Tx, name: &str, quota: Option<i64>) -> Result<TeamFolder> {
    unmoved((tx, name, quota))
}

pub async fn change(tx: &mut Tx, id: i64, change: Change<'_>) -> Result<TeamFolder> {
    unmoved((tx, id, change))
}

pub async fn purge(tx: &mut Tx, id: i64) -> Result<()> {
    unmoved((tx, id))
}
