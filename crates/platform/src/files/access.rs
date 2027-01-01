use std::collections::{BTreeMap, HashMap, HashSet};

use sqlx::{PgConnection, PgPool};

use crate::files::{node_of, refused};
use acloud_base::{Ctx, Db};
use acloud_core::capabilities::covering::files_open_from;
use acloud_core::capabilities::covering::{Asked, Cover, covers, covers_by_kind, needed_to_write};
use acloud_core::iam::Iam;
use acloud_files::{Entry, Permissions, Which, find, readers};
use acloud_people::agents::inside_of;
use acloud_rights::{
    Call as Invocation, Error as CapabilityError, Principal, Result as CapabilityResult,
};

const IS_ENABLED: &str = "SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND NOT is_disabled)";

pub(super) struct Access {
    pub(super) grantor: i64,
    pub(super) since: i64,
    pub(super) entry: Entry,
    pub(super) viewer: i64,
    acting: Option<i64>,
    is_write_given: bool,
}

impl Access {
    pub(super) fn writes(&self, entry: &Entry) -> bool {
        self.acting.is_some()
            && self.is_write_given
            && entry.permissions.allows(needed_to_write(entry.node.is_dir))
    }

    pub(super) fn is_writable(&self) -> bool {
        self.writes(&self.entry)
    }
}

const fn acting_of(by: &Invocation) -> Option<i64> {
    match &by.principal {
        Principal::User(person) => Some(*person),
        Principal::Service(_) => None,
    }
}

#[derive(Clone, Copy)]
struct Reader<'a> {
    tenant: &'a str,
    plugin: &'a str,
    acting: Option<i64>,
    with_kinds: bool,
    by_kind_only: bool,
}

impl<'a> Reader<'a> {
    fn of(by: &'a Invocation) -> Self {
        let holder = (by.tenant.as_str(), by.plugin.as_str());
        let mut reader = Self::given(holder, acting_of(by));
        reader.with_kinds = by.agent_key.is_none();
        reader
    }

    const fn given((tenant, plugin): (&'a str, &'a str), acting: Option<i64>) -> Self {
        Self {
            tenant,
            plugin,
            acting,
            with_kinds: false,
            by_kind_only: false,
        }
    }
}

#[derive(Clone)]
pub struct FileAccess {
    pub(super) db: PgPool,
    pub(super) iam: Iam,
}

impl FileAccess {
    pub(crate) const fn new(db: PgPool, iam: Iam) -> Self {
        Self { db, iam }
    }

    pub async fn require_open_from(&self, by: &Invocation, zone: &str) -> CapabilityResult<()> {
        if acting_of(by).is_none() {
            return Ok(());
        }
        let mut c = self.db.acquire().await?;
        if files_open_from(&mut c, zone).await.map_err(refused)? {
            return Ok(());
        }
        Err(CapabilityError::Denied)
    }

    pub(super) fn as_person(&self, person: i64) -> (Db, Ctx<'_>) {
        (Db::new(self.db.clone()), Ctx::person(person, &self.iam))
    }

    pub(super) async fn seen(&self, person: i64, nodes: &[i64]) -> CapabilityResult<Vec<Entry>> {
        let mut c = self.db.acquire().await?;
        self.seen_on(&mut c, person, nodes).await
    }

    async fn seen_on(
        &self,
        c: &mut PgConnection,
        person: i64,
        nodes: &[i64],
    ) -> CapabilityResult<Vec<Entry>> {
        let ctx = Ctx::person(person, &self.iam);
        match find(c, &ctx, Which::Ids(nodes)).await {
            Ok(found) => Ok(found
                .into_iter()
                .filter(|entry| entry.permissions.allows(Permissions::READ))
                .collect()),
            Err(acloud_base::Error::Forbidden) => Ok(Vec::new()),
            Err(error) => Err(refused(error)),
        }
    }

    pub(crate) async fn opening(
        &self,
        by: &Invocation,
        file: &str,
        people: &[i64],
    ) -> CapabilityResult<Vec<i64>> {
        let node = node_of(file)?;
        let access = self.file_access(by, node).await?;
        let (db, ctx) = self.as_person(access.viewer);
        let mut c = db.connection().await.map_err(refused)?;
        readers(&mut c, &ctx, node, people).await.map_err(refused)
    }

    pub(super) async fn access_viewed(
        &self,
        holder: (&str, &str),
        person: i64,
        node: i64,
    ) -> CapabilityResult<Access> {
        let mut reader = Reader::given(holder, Some(person));
        reader.with_kinds = true;
        let mut found = self.access_each(reader, &[node]).await?;
        found.remove(&node).ok_or(CapabilityError::NotFound)
    }

    pub(super) async fn access_by_kind(
        &self,
        holder: (&str, &str),
        person: i64,
        nodes: &[i64],
    ) -> CapabilityResult<HashMap<i64, Access>> {
        let mut c = self.db.acquire().await?;
        self.access_by_kind_on(&mut c, holder, person, nodes).await
    }

    pub(super) async fn access_by_kind_on(
        &self,
        c: &mut PgConnection,
        holder: (&str, &str),
        person: i64,
        nodes: &[i64],
    ) -> CapabilityResult<HashMap<i64, Access>> {
        let mut reader = Reader::given(holder, Some(person));
        reader.by_kind_only = true;
        self.access_on(c, reader, nodes).await
    }

    pub(super) async fn file_access(&self, by: &Invocation, node: i64) -> CapabilityResult<Access> {
        let mut found = self.access_each(Reader::of(by), &[node]).await?;
        found.remove(&node).ok_or(CapabilityError::NotFound)
    }

    pub(super) async fn access_of(
        &self,
        holder: (&str, &str),
        acting: Option<i64>,
        node: i64,
    ) -> CapabilityResult<Access> {
        let reader = Reader::given(holder, acting);
        let mut found = self.access_each(reader, &[node]).await?;
        found.remove(&node).ok_or(CapabilityError::NotFound)
    }

    pub(super) async fn still_read(
        &self,
        by: &Invocation,
        person: i64,
        nodes: &[i64],
    ) -> CapabilityResult<HashSet<i64>> {
        let holder = (by.tenant.as_str(), by.plugin.as_str());
        let mut reader = Reader::given(holder, Some(person));
        reader.with_kinds = true;
        let mut c = self.db.acquire().await?;
        let is_enabled = sqlx::query_scalar(IS_ENABLED).bind(person);
        if !is_enabled.fetch_one(&mut *c).await? {
            return Ok(HashSet::new());
        }
        let readable = self.access_on(&mut c, reader, nodes).await?;
        let mut found: HashSet<i64> = readable.into_keys().collect();
        if let Some(key) = by.agent_key {
            let asked: Vec<i64> = found.iter().copied().collect();
            found = inside_of(&mut c, (key, person), &asked)
                .await
                .map_err(refused)?;
        }
        Ok(found)
    }

    pub(super) async fn file_access_each(
        &self,
        by: &Invocation,
        nodes: &[i64],
    ) -> CapabilityResult<HashMap<i64, Access>> {
        self.access_each(Reader::of(by), nodes).await
    }

    async fn access_each(
        &self,
        reader: Reader<'_>,
        nodes: &[i64],
    ) -> CapabilityResult<HashMap<i64, Access>> {
        let mut c = self.db.acquire().await?;
        self.access_on(&mut c, reader, nodes).await
    }

    async fn access_on(
        &self,
        c: &mut PgConnection,
        reader: Reader<'_>,
        nodes: &[i64],
    ) -> CapabilityResult<HashMap<i64, Access>> {
        let acting = reader.acting;
        let asked = |node: &i64| Asked {
            tenant: reader.tenant,
            plugin: reader.plugin,
            acting,
            node: *node,
            with_kinds: reader.with_kinds,
        };
        let asked: Vec<Asked<'_>> = nodes.iter().map(asked).collect();
        let found = if reader.by_kind_only {
            covers_by_kind(c, &asked).await
        } else {
            covers(c, &asked).await
        };
        let covering = found.map_err(refused)?;
        let mut of_viewer: BTreeMap<i64, HashMap<i64, Cover>> = BTreeMap::new();
        for (node, cover) in nodes.iter().zip(covering) {
            if let Some(cover) = cover {
                of_viewer
                    .entry(cover.viewer)
                    .or_default()
                    .insert(*node, cover);
            }
        }
        let mut found = HashMap::new();
        for (viewer, covered) in of_viewer {
            let nodes: Vec<i64> = covered.keys().copied().collect();
            for entry in self.seen_on(c, viewer, &nodes).await? {
                if let Some(cover) = covered.get(&entry.node.id) {
                    found.insert(entry.node.id, shown(cover, acting, entry));
                }
            }
        }
        Ok(found)
    }
}

const fn shown(cover: &Cover, acting: Option<i64>, entry: Entry) -> Access {
    Access {
        grantor: cover.grantor,
        since: cover.since,
        entry,
        viewer: cover.viewer,
        acting,
        is_write_given: cover.is_write_given,
    }
}
