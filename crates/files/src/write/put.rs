use acloud_base::secret::unix_now;
use acloud_base::{Ctx, Error, Result, Tx, only};
use sqlx::PgConnection;

use super::{Clash, Condition, Draft, Put, To, Written, child, first_free, mime_for};
use crate::blobs::release;
use crate::held::{Held, bump, hold, look};
use crate::history::{record, record_running};
use crate::limits::{require_bytes, require_nodes};
use crate::locks::{Spot, require_free};
use crate::names::{numbered, validate_checksum, validate_name};
use crate::versions::MAX_VERSIONS;
use crate::{Node, Permissions, Which, find};

const INSERT_FILE: &str = include_str!("../../sql/write/insert_file.sql");
const OVERWRITE: &str = include_str!("../../sql/write/overwrite.sql");
const OVERWRITE_DRAFT: &str = include_str!("../../sql/write/overwrite_draft.sql");
const DRAFT_STATE: &str = "SELECT draft_by, draft_at FROM nodes WHERE id = $1";

struct Place {
    folder: i64,
    owner: i64,
    name: String,
    old: Option<Node>,
}

pub async fn put(tx: &mut Tx, ctx: &Ctx<'_>, put: &Put<'_>) -> Result<Written> {
    let person = ctx.require_person()?;
    validate_checksum(put.checksum)?;
    let place = admitted(tx, ctx, (put.to, put.condition)).await?;
    let c = tx.conn().await?;
    require_room(c, &place, put).await?;
    let (id, continues) = match &place.old {
        Some(old) => (old.id, overwrite(c, person, &place.name, put, old).await?),
        None => (insert(c, person, &place, put).await?, false),
    };
    let old_size = place.old.as_ref().map_or(0, |old| old.size);
    bump(c, place.folder, put.blob.size - old_size).await?;
    let is_created = place.old.is_none();
    if continues {
        record_running(c, id, person).await?;
    } else {
        let kind = if is_created { "created" } else { "updated" };
        record(c, id, person, kind, None).await?;
    }
    Ok(Written {
        entry: only(find(c, ctx, Which::Ids(&[id])).await?)?,
        is_created,
    })
}

pub async fn require_writable(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    (folder, name): (i64, &str),
    replaces: bool,
) -> Result<()> {
    let held = look(c, ctx, folder).await?;
    let old = match replaces {
        true => child(c, folder, name).await?,
        false => None,
    };
    match old {
        Some(old) => look(c, ctx, old.id).await?.require(Permissions::UPDATE),
        None => held.require(Permissions::CREATE),
    }
}

pub async fn require_admitted(
    tx: &mut Tx,
    ctx: &Ctx<'_>,
    (file, size): (i64, i64),
    condition: Condition<'_>,
) -> Result<()> {
    let place = admitted(tx, ctx, (To::File(file), condition)).await?;
    require_bytes(tx.conn().await?, place.owner, size).await
}

async fn admitted(
    tx: &mut Tx,
    ctx: &Ctx<'_>,
    (to, condition): (To<'_>, Condition<'_>),
) -> Result<Place> {
    let place = place(tx, ctx, to).await?;
    condition.require_met(place.old.as_ref())?;
    let spot = place
        .old
        .as_ref()
        .map_or(Spot::NewIn(place.folder), |old| Spot::Node(old.id));
    require_free(tx.conn().await?, ctx, &[spot]).await?;
    Ok(place)
}

async fn place(tx: &mut Tx, ctx: &Ctx<'_>, to: To<'_>) -> Result<Place> {
    match to {
        To::File(id) => over_file(hold(tx, ctx, id).await?),
        To::Folder { id, name, clash } => {
            let name = validate_name(name)?;
            let folder = hold(tx, ctx, id).await?;
            in_folder(tx.conn().await?, &folder, name, clash).await
        }
    }
}

impl Condition<'_> {
    fn require_met(self, old: Option<&Node>) -> Result<()> {
        match self {
            Self::EtagIs(etag) if old.is_none_or(|old| old.etag != etag) => Err(Error::Changed),
            Self::EtagIs(_) | Self::None => Ok(()),
        }
    }
}

fn over_file(file: Held) -> Result<Place> {
    file.require(Permissions::UPDATE)?;
    let folder = file.live_parent()?;
    if file.node.is_dir {
        return Err(Error::NotFound);
    }
    Ok(Place {
        folder,
        owner: file.node.owner_id,
        name: file.node.name.clone(),
        old: Some(file.node),
    })
}

async fn in_folder(
    c: &mut PgConnection,
    folder: &Held,
    name: String,
    clash: Clash,
) -> Result<Place> {
    folder.require(Permissions::READ)?;
    folder.require_live_folder()?;
    let id = folder.node.id;
    let old = match clash {
        Clash::Rename => None,
        Clash::Refuse | Clash::Reuse => child(c, id, &name).await?,
    };
    if old.is_some() && matches!(clash, Clash::Refuse) {
        return Err(Error::AlreadyExists(name));
    }
    let name = match clash {
        Clash::Rename => first_free(c, id, numbered(&name, true)).await?,
        Clash::Refuse | Clash::Reuse => name,
    };
    if old.as_ref().is_some_and(|old| old.is_dir) {
        return Err(Error::invalid("name", "a folder with this name exists"));
    }
    folder.require(match old {
        Some(_) => Permissions::UPDATE,
        None => Permissions::CREATE,
    })?;
    Ok(Place {
        folder: id,
        owner: folder.node.owner_id,
        name,
        old,
    })
}

async fn require_room(c: &mut PgConnection, place: &Place, put: &Put<'_>) -> Result<()> {
    let Some(old) = &place.old else {
        require_bytes(c, place.owner, put.blob.size).await?;
        return require_nodes(c, place.owner, 1).await;
    };
    if old.blob.as_ref() == Some(&put.blob.hash) {
        return Ok(());
    }
    require_bytes(c, place.owner, put.blob.size).await
}

async fn insert(c: &mut PgConnection, person: i64, place: &Place, put: &Put<'_>) -> Result<i64> {
    let now = unix_now();
    Ok(sqlx::query_scalar(INSERT_FILE)
        .bind(place.owner)
        .bind(place.folder)
        .bind(&place.name)
        .bind(put.blob.size)
        .bind(mime_for(&place.name))
        .bind(&put.blob.hash)
        .bind(put.mtime.unwrap_or(now))
        .bind(now)
        .bind(put.checksum)
        .bind(person)
        .fetch_one(c)
        .await?)
}

async fn overwrite(
    c: &mut PgConnection,
    person: i64,
    name: &str,
    put: &Put<'_>,
    old: &Node,
) -> Result<bool> {
    let now = unix_now();
    let continues = match put.draft {
        Some(draft) => continues(c, old.id, person, draft, now).await?,
        None => false,
    };
    if continues {
        let replaced: Option<String> = sqlx::query_scalar(OVERWRITE_DRAFT)
            .bind(old.id)
            .bind(&put.blob.hash)
            .bind(put.blob.size)
            .bind(mime_for(name))
            .bind(put.mtime.unwrap_or(now))
            .bind(put.checksum)
            .bind(person)
            .bind(now)
            .fetch_one(&mut *c)
            .await?;
        if let Some(replaced) = replaced.filter(|blob| *blob != put.blob.hash) {
            release(c, &[&replaced]).await?;
        }
        return Ok(true);
    }
    sqlx::query(OVERWRITE)
        .bind(old.id)
        .bind(&put.blob.hash)
        .bind(put.blob.size)
        .bind(mime_for(name))
        .bind(put.mtime.unwrap_or(now))
        .bind(MAX_VERSIONS - 1)
        .bind(put.checksum)
        .bind(person)
        .bind(put.draft.map(|_| person))
        .bind(put.draft.map(|_| now))
        .execute(c)
        .await?;
    Ok(false)
}

async fn continues(
    c: &mut PgConnection,
    node: i64,
    person: i64,
    draft: Draft,
    now: i64,
) -> Result<bool> {
    if draft.is_checkpoint {
        return Ok(false);
    }
    let (by, at): (Option<i64>, Option<i64>) =
        sqlx::query_as(DRAFT_STATE).bind(node).fetch_one(c).await?;
    Ok(by == Some(person) && at.is_some_and(|at| now - at <= draft.window_seconds))
}
