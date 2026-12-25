use super::super::{Capabilities, CapabilityError, CapabilityResult, Invocation, Principal};
use super::covering::{Asked, covers, needed_to_write};
use super::{node_of, refused};
use crate::files::{Entry, Permissions};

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

impl Capabilities {
    pub(super) async fn seen(&self, person: i64, node: i64) -> CapabilityResult<Option<Entry>> {
        match self.files()?.find(person, node).await {
            Ok(entry) if entry.permissions.allows(Permissions::READ) => Ok(Some(entry)),
            Ok(_) => Ok(None),
            Err(crate::Error::NotFound | crate::Error::Forbidden) => Ok(None),
            Err(error) => Err(refused(error)),
        }
    }

    pub(in crate::capabilities) async fn opening(
        &self,
        invocation: &Invocation,
        file: &str,
        people: &[i64],
    ) -> CapabilityResult<Vec<i64>> {
        let node = node_of(file)?;
        self.file_access(invocation, node).await?;
        self.files()?.readers(node, people).await.map_err(refused)
    }

    pub(super) async fn file_access(
        &self,
        invocation: &Invocation,
        node: i64,
    ) -> CapabilityResult<Access> {
        let acting = match &invocation.principal {
            Principal::User(person) => Some(*person),
            Principal::Service(_) => None,
        };
        let holder = (invocation.tenant.as_str(), invocation.plugin.as_str());
        self.access_of(holder, acting, node).await
    }

    pub(super) async fn access_of(
        &self,
        (tenant, plugin): (&str, &str),
        acting: Option<i64>,
        node: i64,
    ) -> CapabilityResult<Access> {
        let asked = Asked {
            tenant,
            plugin,
            acting,
            node,
        };
        let covering = {
            let mut connection = self.db.acquire().await?;
            covers(&mut connection, &[asked]).await.map_err(refused)?
        };
        let cover = covering.into_iter().flatten().next();
        let cover = cover.ok_or(CapabilityError::NotFound)?;
        let entry = self.seen(cover.viewer, node).await?;
        Ok(Access {
            grantor: cover.grantor,
            since: cover.since,
            entry: entry.ok_or(CapabilityError::NotFound)?,
            viewer: cover.viewer,
            acting,
            is_write_given: cover.is_write_given,
        })
    }
}
