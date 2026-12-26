use std::collections::HashSet;

use acloud_base::{Actor, Gate};
use sqlx::PgConnection;

use super::Picking;
use super::read::limits;
use super::read::{
    children, children_page, crumbs, crumbs_of, find, find_each, recent, root, search, starred,
    trashed, usage,
};
use super::{Crumb, Entry, Files, Permissions, PlaceFilter, Usage, mounts, sql};
use crate::iam::Lenses;
use crate::secret::unix_now;
use crate::{Error, Result};

const HELD: &str = "SELECT id, CASE WHEN owner_id = $1 THEN 31 ELSE share_bits($1, id, $3) END
    FROM nodes WHERE id = ANY($2)";

impl Files {
    pub(crate) async fn lensed(&self, user_id: i64, mut entries: Vec<Entry>) -> Result<Vec<Entry>> {
        let lens = self.iam.file_lens(user_id).await?;
        if !lens.is_plain() {
            for entry in &mut entries {
                entry.permissions =
                    Permissions::from_bits(lens.effective(entry.permissions.bits()));
                if !entry.permissions.allows(Permissions::READ) {
                    entry.node.blob = None;
                    entry.node.checksum = None;
                    entry.has_preview = false;
                }
            }
        }
        Ok(entries)
    }

    pub async fn root(&self, user_id: i64) -> Result<Entry> {
        let entry = root(&mut *self.db.acquire().await?, user_id).await?;
        self.lensed(user_id, vec![entry])
            .await?
            .pop()
            .ok_or(Error::NotFound)
    }

    pub async fn find(&self, user_id: i64, node_id: i64) -> Result<Entry> {
        let entry = find(&mut *self.db.acquire().await?, user_id, node_id).await?;
        self.lensed(user_id, vec![entry])
            .await?
            .pop()
            .ok_or(Error::NotFound)
    }

    pub(crate) async fn find_each(&self, user_id: i64, node_ids: &[i64]) -> Result<Vec<Entry>> {
        let found = find_each(&mut *self.db.acquire().await?, user_id, node_ids).await?;
        self.lensed(user_id, found).await
    }

    pub(crate) async fn children_page(
        &self,
        user_id: i64,
        node_id: i64,
        page: (&str, i64),
    ) -> Result<Vec<Entry>> {
        let found = {
            let conn = &mut *self.db.acquire().await?;
            children_page(conn, user_id, node_id, page).await?
        };
        self.lensed(user_id, found).await
    }

    pub(super) async fn require_readable(&self, user_id: i64, node_id: i64) -> Result<Entry> {
        let entry = self.find(user_id, node_id).await?;
        entry.permissions.require(Permissions::READ)?;
        Ok(entry)
    }

    pub(crate) async fn unreadable(&self, user_id: i64, nodes: &[i64]) -> Result<HashSet<i64>> {
        let connection = &mut *self.db.acquire().await?;
        unreadable(connection, &self.iam, user_id, nodes).await
    }

    pub(crate) async fn readers(&self, node_id: i64, people: &[i64]) -> Result<Vec<i64>> {
        let mut connection = self.db.acquire().await?;
        let held: Vec<(i64, i32)> = sqlx::query_as(sql::READERS.as_str())
            .bind(people)
            .bind(unix_now())
            .bind(node_id)
            .fetch_all(&mut *connection)
            .await?;
        let everyone = people.iter().copied().collect();
        let lenses = Lenses::load(&mut connection, &everyone).await?;
        Ok(held
            .into_iter()
            .filter(|(person, bits)| {
                let bits = lenses.of(*person).effective(*bits);
                Permissions::from_bits(bits).allows(Permissions::READ)
            })
            .map(|(person, _)| person)
            .collect())
    }

    pub async fn children(&self, user_id: i64, node_id: i64) -> Result<Vec<Entry>> {
        let found = children(&mut *self.db.acquire().await?, user_id, node_id).await?;
        self.lensed(user_id, found).await
    }

    pub async fn crumbs(&self, user_id: i64, node_id: i64) -> Result<Vec<Crumb>> {
        crumbs(&mut *self.db.acquire().await?, user_id, node_id).await
    }

    pub async fn crumbs_of(&self, user_id: i64, entry: &Entry) -> Result<Vec<Crumb>> {
        crumbs_of(&mut *self.db.acquire().await?, user_id, entry).await
    }

    pub async fn recent(&self, user_id: i64, limit: i64) -> Result<Vec<Entry>> {
        let found = recent(&mut *self.db.acquire().await?, user_id, limit).await?;
        self.lensed(user_id, found).await
    }

    pub async fn starred(&self, user_id: i64) -> Result<Vec<Entry>> {
        let found = starred(&mut *self.db.acquire().await?, user_id).await?;
        self.lensed(user_id, found).await
    }

    pub async fn shared_with(&self, user_id: i64) -> Result<Vec<Entry>> {
        let found = mounts::load(&mut *self.db.acquire().await?, user_id).await?;
        self.lensed(user_id, found).await
    }

    pub async fn trashed(&self, user_id: i64) -> Result<Vec<Entry>> {
        let found = trashed(&mut *self.db.acquire().await?, user_id).await?;
        self.lensed(user_id, found).await
    }

    pub async fn search(&self, user_id: i64, query: &str, limit: i64) -> Result<Vec<Entry>> {
        self.search_in(user_id, query, limit, PlaceFilter::Any)
            .await
    }

    pub async fn search_in(
        &self,
        user_id: i64,
        query: &str,
        limit: i64,
        place: PlaceFilter,
    ) -> Result<Vec<Entry>> {
        if query.trim().is_empty() {
            return Ok(Vec::new());
        }
        let any = Picking::default();
        let found = {
            let conn = &mut *self.db.acquire().await?;
            search(conn, user_id, query, limit, place, &any).await?
        };
        self.lensed(user_id, found).await
    }

    pub async fn suggest(
        &self,
        user_id: i64,
        query: &str,
        limit: i64,
        picking: &Picking,
    ) -> Result<Vec<Entry>> {
        let found = {
            let conn = &mut *self.db.acquire().await?;
            search(conn, user_id, query, limit, PlaceFilter::Any, picking).await?
        };
        self.lensed(user_id, found).await
    }

    pub async fn usage(&self, user_id: i64) -> Result<Usage> {
        usage(&mut *self.db.acquire().await?, user_id).await
    }

    pub async fn name_quota(&self, node_id: i64, error: Error) -> Error {
        if !matches!(error, Error::QuotaExceeded) {
            return error;
        }
        let owner: std::result::Result<i64, sqlx::Error> =
            sqlx::query_scalar("SELECT owner_id FROM nodes WHERE id = $1")
                .bind(node_id)
                .fetch_one(&self.db)
                .await;
        match owner {
            Ok(owner) => match self.db.acquire().await {
                Ok(mut conn) => super::write::quota_error(&mut conn, owner).await,
                Err(_) => error,
            },
            Err(_) => error,
        }
    }

    pub async fn upload_limit(&self, user_id: i64, parent_id: i64) -> Result<Option<i64>> {
        limits(&mut *self.db.acquire().await?, user_id, parent_id).await
    }
}

pub(crate) async fn unreadable(
    connection: &mut PgConnection,
    gate: &dyn Gate,
    user_id: i64,
    nodes: &[i64],
) -> Result<HashSet<i64>> {
    if nodes.is_empty() {
        return Ok(HashSet::new());
    }
    let lenses = gate
        .lenses(&mut *connection, &[Actor::Person(user_id)])
        .await?;
    let left_of = |held: i32| {
        let left = lenses.first().and_then(|lens| {
            let slot = usize::try_from(held).ok()?;
            lens.table().get(slot).copied()
        });
        Permissions::from_bits(left.unwrap_or(0))
    };
    let takes_nothing = (0..=Permissions::ALL.bits()).all(|held| left_of(held).bits() == held);
    if takes_nothing {
        return Ok(HashSet::new());
    }
    let held: Vec<(i64, i32)> = sqlx::query_as(HELD)
        .bind(user_id)
        .bind(nodes)
        .bind(unix_now())
        .fetch_all(connection)
        .await?;
    let is_closed = |bits: i32| !left_of(bits).allows(Permissions::READ);
    Ok(held
        .into_iter()
        .filter(|(_, bits)| is_closed(*bits))
        .map(|(node, _)| node)
        .collect())
}
