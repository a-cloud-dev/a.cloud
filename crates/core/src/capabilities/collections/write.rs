use sqlx::{Postgres, Transaction};

use super::{
    Capabilities, CapabilityError, CapabilityResult, Held, Invocation, Key, holder, number,
};
use crate::collections::{Collection, Object, remove_in, validate_uri, vcard, write_in};
use crate::files::Condition;
use crate::secret::random_token;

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

pub(super) struct Writing {
    pub(super) tx: Transaction<'static, Postgres>,
    pub(super) all: Vec<Held>,
    pub(super) written: Vec<Written>,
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

fn file_name(uid: &str) -> String {
    let base: String = uid
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .take(100)
        .collect();
    format!("{base}-{}.vcf", random_token(6).to_lowercase())
}

pub(super) fn uri_for(uid: &str) -> String {
    let wanted = format!("{uid}.vcf");
    if validate_uri(&wanted).is_ok() {
        wanted
    } else {
        file_name(uid)
    }
}

pub(super) fn require_uid(data: &str, uid: &str) -> CapabilityResult<()> {
    if vcard::extract(data)?.uid == uid {
        return Ok(());
    }
    Err(CapabilityError::Invalid(
        "the UID differs from the key".into(),
    ))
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
    if found.is_some() && !held.sees_details() {
        return Err(CapabilityError::Denied);
    }
    Ok(found)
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
) -> CapabilityResult<String> {
    let taken: Option<Object> = sqlx::query_as(NAMED)
        .bind(collection.id)
        .bind(&wanted)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(match taken {
        Some(_) => file_name(uid),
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

    pub async fn apply_operations(
        &self,
        invocation: &Invocation,
        operations: &[Operation],
    ) -> CapabilityResult<Vec<Written>> {
        let actor = self.require_user(invocation).await?;
        if operations.len() > MAX_OPERATIONS {
            return Err(CapabilityError::Limit("at most 200 operations".into()));
        }
        let all = self.writable(actor, operations).await?;
        let ids: Vec<i64> = all.iter().map(|held| held.collection.id).collect();
        let mut tx = self.db.begin().await?;
        sqlx::query(LOCK).bind(&ids).execute(&mut *tx).await?;
        let mut writing = Writing {
            tx,
            all,
            written: Vec::new(),
        };
        if !writing.add_together(operations).await? {
            for operation in operations {
                writing.operate(operation).await?;
            }
        }
        writing.tx.commit().await?;
        Ok(writing.written)
    }
}

impl Writing {
    async fn operate(&mut self, operation: &Operation) -> CapabilityResult<()> {
        match operation {
            Operation::Put { key, data, etag } => self.put(key, data, etag.as_deref()).await,
            Operation::Remove { key, etag } => self.remove(key, etag).await,
            Operation::Move { key, etag, target } => self.move_into(key, etag, target).await,
        }
    }

    async fn put(&mut self, key: &Key, data: &str, etag: Option<&str>) -> CapabilityResult<()> {
        require_uid(data, &key.uid)?;
        let held = holder(&self.all, number(&key.collection)?)?;
        let uri = match etag {
            Some(etag) => current(&mut self.tx, held, &key.uid, etag).await?.uri,
            None if existing(&mut self.tx, held, &key.uid).await?.is_some() => {
                return Err(changed());
            }
            None => {
                let wanted = uri_for(&key.uid);
                free_name(&mut self.tx, &held.collection, wanted, &key.uid).await?
            }
        };
        let tx = &mut self.tx;
        let (_, stored) = write_in(tx, &held.collection, &uri, data, &Condition::None).await?;
        self.written.push(Written {
            key: key.clone(),
            etag: Some(stored.etag),
        });
        Ok(())
    }

    async fn remove(&mut self, key: &Key, etag: &str) -> CapabilityResult<()> {
        let held = holder(&self.all, number(&key.collection)?)?;
        let old = current(&mut self.tx, held, &key.uid, etag).await?;
        remove_in(&mut self.tx, &held.collection, &old.uri, Some(etag)).await?;
        self.written.push(Written {
            key: key.clone(),
            etag: None,
        });
        Ok(())
    }

    async fn move_into(&mut self, key: &Key, etag: &str, target: &str) -> CapabilityResult<()> {
        let source = holder(&self.all, number(&key.collection)?)?;
        let into = holder(&self.all, number(target)?)?;
        if source.collection.owner_id != into.collection.owner_id
            || source.collection.id == into.collection.id
        {
            return Err(CapabilityError::Invalid(
                "move between two collections of one owner".into(),
            ));
        }
        let old = current(&mut self.tx, source, &key.uid, etag).await?;
        let uri = free_name(&mut self.tx, &into.collection, old.uri.clone(), &key.uid).await?;
        remove_in(&mut self.tx, &source.collection, &old.uri, Some(etag)).await?;
        let condition = Condition::MustNotExist;
        let tx = &mut self.tx;
        let (_, stored) = write_in(tx, &into.collection, &uri, &old.data, &condition).await?;
        self.written.push(Written {
            key: into.key(key.uid.clone()),
            etag: Some(stored.etag),
        });
        Ok(())
    }
}
