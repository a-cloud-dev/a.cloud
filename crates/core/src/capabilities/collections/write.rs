use sqlx::{Postgres, Transaction};

use super::{
    Capabilities, CapabilityError, CapabilityResult, Held, Invocation, Key, holder, number,
};
use crate::calendar::Prepared;
use crate::collections::{Collection, Kind, Object, remove_in, write_in};
use crate::files::Condition;
use crate::secret::random_token;
use crate::users::User;

const LOCK: &str = include_str!("../../../sql/port/lock.sql");
const BY_UID: &str = include_str!("../../../sql/collections/object_by_uid.sql");
const NAMED: &str = include_str!("../../../sql/collections/object.sql");
const MAX_OPERATIONS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    Put {
        key: Key,
        data: String,
        etag: Option<String>,
    },
    Remove {
        key: Key,
        etag: String,
    },
    Move {
        key: Key,
        etag: String,
        target: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub key: Key,
    pub etag: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Applied {
    pub items: Vec<Written>,
    pub not_notified: Vec<String>,
}

pub(super) struct Writing<'a> {
    pub(super) tx: Transaction<'static, Postgres>,
    pub(super) all: Vec<Held>,
    owners: &'a [User],
    pub(super) applied: Applied,
    scheduled: Vec<Prepared>,
    invites: bool,
}

impl Operation {
    pub(super) fn key(&self) -> &Key {
        match self {
            Self::Put { key, .. } | Self::Remove { key, .. } | Self::Move { key, .. } => key,
        }
    }

    fn targets(&self) -> impl Iterator<Item = &String> {
        let target = match self {
            Self::Move { target, .. } => Some(target),
            _ => None,
        };
        std::iter::once(&self.key().collection).chain(target)
    }
}

fn changed() -> CapabilityError {
    CapabilityError::Conflict("changed".into())
}

fn file_name(uid: &str, kind: Kind) -> String {
    let base: String = uid
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .take(100)
        .collect();
    let extension = match kind {
        Kind::Calendar => "ics",
        Kind::AddressBook => "vcf",
    };
    format!("{base}-{}.{extension}", random_token(6).to_lowercase())
}

pub(super) fn uri_for(uid: &str, kind: Kind) -> String {
    let extension = match kind {
        Kind::Calendar => "ics",
        Kind::AddressBook => "vcf",
    };
    let wanted = format!("{uid}.{extension}");
    if crate::collections::validate_uri(&wanted).is_ok() {
        wanted
    } else {
        file_name(uid, kind)
    }
}

pub(super) fn uid_of(data: &str, kind: Kind) -> CapabilityResult<String> {
    Ok(match kind {
        Kind::Calendar => crate::collections::ical::extract(data)?.uid,
        Kind::AddressBook => crate::collections::vcard::extract(data)?.uid,
    })
}

async fn existing(
    tx: &mut Transaction<'_, Postgres>,
    held: &Held,
    uid: &str,
) -> CapabilityResult<Option<Object>> {
    let found: Option<Object> = sqlx::query_as(BY_UID)
        .bind(held.collection.id)
        .bind(uid)
        .fetch_optional(&mut **tx)
        .await?;
    match found {
        Some(object) if held.shape(object.clone())?.is_none_or(|seen| seen.masked) => {
            Err(CapabilityError::Denied)
        }
        other => Ok(other),
    }
}

async fn current(
    tx: &mut Transaction<'_, Postgres>,
    held: &Held,
    uid: &str,
    etag: &str,
) -> CapabilityResult<Object> {
    let found = existing(tx, held, uid).await?.ok_or_else(changed)?;
    if found.etag == etag {
        Ok(found)
    } else {
        Err(changed())
    }
}

async fn free_name(
    tx: &mut Transaction<'_, Postgres>,
    collection: &Collection,
    wanted: String,
    uid: &str,
    kind: Kind,
) -> CapabilityResult<String> {
    let taken: Option<Object> = sqlx::query_as(NAMED)
        .bind(collection.id)
        .bind(&wanted)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(match taken {
        Some(_) => file_name(uid, kind),
        None => wanted,
    })
}

impl Capabilities {
    async fn writable(&self, actor: i64, operations: &[Operation]) -> CapabilityResult<Vec<Held>> {
        let mut ids = operations
            .iter()
            .flat_map(Operation::targets)
            .map(|id| number(id))
            .collect::<CapabilityResult<Vec<_>>>()?;
        ids.sort_unstable();
        ids.dedup();
        let all = self.held_all(actor, &ids).await?;
        if all.iter().all(Held::can_write) {
            Ok(all)
        } else {
            Err(CapabilityError::Denied)
        }
    }

    async fn owners(&self, all: &[Held]) -> CapabilityResult<Vec<User>> {
        let mut owners: Vec<User> = Vec::new();
        for held in all {
            let id = held.collection.owner_id;
            if owners.iter().all(|owner| owner.id != id) {
                owners.push(self.dav.calendars.user_by_id(id).await?);
            }
        }
        Ok(owners)
    }

    pub async fn apply_operations(
        &self,
        invocation: &Invocation,
        operations: &[Operation],
    ) -> CapabilityResult<Applied> {
        self.write(invocation, operations, true).await
    }

    pub async fn apply_quietly(
        &self,
        invocation: &Invocation,
        operations: &[Operation],
    ) -> CapabilityResult<Applied> {
        self.write(invocation, operations, false).await
    }

    async fn write(
        &self,
        invocation: &Invocation,
        operations: &[Operation],
        invites: bool,
    ) -> CapabilityResult<Applied> {
        let actor = self.require_user(invocation).await?;
        if operations.len() > MAX_OPERATIONS {
            return Err(CapabilityError::Limit("at most 200 operations".into()));
        }
        let all = self.writable(actor, operations).await?;
        let owners = self.owners(&all).await?;
        let ids: Vec<i64> = all.iter().map(|held| held.collection.id).collect();
        let mut tx = self.db.begin().await?;
        sqlx::query(LOCK).bind(&ids).execute(&mut *tx).await?;
        let mut writing = Writing {
            tx,
            all,
            owners: &owners,
            applied: Applied::default(),
            scheduled: Vec::new(),
            invites,
        };
        if !self.add_together(&mut writing, operations).await? {
            for operation in operations {
                self.operate(&mut writing, operation).await?;
            }
        }
        writing.tx.commit().await?;
        for prepared in &writing.scheduled {
            self.dav.calendars.deliver(prepared).await;
        }
        Ok(writing.applied)
    }

    async fn operate(
        &self,
        writing: &mut Writing<'_>,
        operation: &Operation,
    ) -> CapabilityResult<()> {
        match operation {
            Operation::Put { key, data, etag } => {
                self.put_one(writing, key, data, etag.as_deref()).await
            }
            Operation::Remove { key, etag } => self.remove_one(writing, key, etag).await,
            Operation::Move { key, etag, target } => move_one(writing, key, etag, target).await,
        }
    }

    pub(super) async fn schedule(
        &self,
        writing: &mut Writing<'_>,
        collection: i64,
        old: Option<&str>,
        new: Option<&str>,
    ) -> CapabilityResult<Option<String>> {
        let held = holder(&writing.all, collection)?;
        if held.kind() != Kind::Calendar || !writing.invites {
            return Ok(None);
        }
        let owner = writing
            .owners
            .iter()
            .find(|owner| owner.id == held.collection.owner_id)
            .ok_or(CapabilityError::NotFound)?;
        let prepared = self.dav.calendars.prepare(owner, old, new).await?;
        let text = prepared.text.clone();
        writing
            .applied
            .not_notified
            .extend(prepared.not_notified.clone());
        writing.scheduled.push(prepared);
        Ok(text)
    }

    async fn put_one(
        &self,
        writing: &mut Writing<'_>,
        key: &Key,
        data: &str,
        etag: Option<&str>,
    ) -> CapabilityResult<()> {
        let id = number(&key.collection)?;
        let held = holder(&writing.all, id)?;
        let kind = held.kind();
        if uid_of(data, kind)? != key.uid {
            return Err(CapabilityError::Invalid(
                "the UID differs from the key".into(),
            ));
        }
        let old = match etag {
            Some(etag) => Some(current(&mut writing.tx, held, &key.uid, etag).await?),
            None => match existing(&mut writing.tx, held, &key.uid).await? {
                Some(_) => return Err(changed()),
                None => None,
            },
        };
        let text = self
            .schedule(
                writing,
                id,
                old.as_ref().map(|old| old.data.as_str()),
                Some(data),
            )
            .await?;
        let collection = &holder(&writing.all, id)?.collection;
        let uri = match old {
            Some(old) => old.uri,
            None => {
                let wanted = uri_for(&key.uid, kind);
                free_name(&mut writing.tx, collection, wanted, &key.uid, kind).await?
            }
        };
        let data = text.as_deref().unwrap_or(data);
        let (_, stored) = write_in(
            &mut writing.tx,
            collection,
            kind,
            &uri,
            data,
            &Condition::None,
        )
        .await?;
        writing.applied.items.push(Written {
            key: key.clone(),
            etag: Some(stored.etag),
        });
        Ok(())
    }

    async fn remove_one(
        &self,
        writing: &mut Writing<'_>,
        key: &Key,
        etag: &str,
    ) -> CapabilityResult<()> {
        let id = number(&key.collection)?;
        let held = holder(&writing.all, id)?;
        let old = current(&mut writing.tx, held, &key.uid, etag).await?;
        self.schedule(writing, id, Some(&old.data), None).await?;
        let collection = &holder(&writing.all, id)?.collection;
        remove_in(&mut writing.tx, collection, &old.uri, Some(etag)).await?;
        writing.applied.items.push(Written {
            key: key.clone(),
            etag: None,
        });
        Ok(())
    }
}

async fn move_one(
    writing: &mut Writing<'_>,
    key: &Key,
    etag: &str,
    target: &str,
) -> CapabilityResult<()> {
    let source = holder(&writing.all, number(&key.collection)?)?;
    let into = holder(&writing.all, number(target)?)?;
    let is_alike = source.kind() == into.kind()
        && source.collection.owner_id == into.collection.owner_id
        && source.collection.id != into.collection.id;
    if !is_alike {
        return Err(CapabilityError::Invalid(
            "move between two collections of one kind and owner".into(),
        ));
    }
    let old = current(&mut writing.tx, source, &key.uid, etag).await?;
    let kind = into.kind();
    let uri = free_name(
        &mut writing.tx,
        &into.collection,
        old.uri.clone(),
        &key.uid,
        kind,
    )
    .await?;
    remove_in(&mut writing.tx, &source.collection, &old.uri, Some(etag)).await?;
    let (_, stored) = write_in(
        &mut writing.tx,
        &into.collection,
        kind,
        &uri,
        &old.data,
        &Condition::MustNotExist,
    )
    .await?;
    writing.applied.items.push(Written {
        key: into.key(key.uid.clone()),
        etag: Some(stored.etag),
    });
    Ok(())
}
