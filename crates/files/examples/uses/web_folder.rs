use acloud_base::{Ask, Ctx, Db, Error, Gate, Page, Result, only};
use acloud_files::{Crumb, Entry, Of, View, Which, find, list, paths};

pub struct Folder {
    pub folder: Entry,
    pub crumbs: Vec<Crumb>,
    pub entries: Page<Entry>,
}

pub async fn root(db: &Db, gate: &dyn Gate, me: i64, view: &View, ask: &Ask) -> Result<Folder> {
    folder(db, &Ctx::person(me, gate), Which::Path(&[]), view, ask).await
}

pub async fn show(
    db: &Db,
    gate: &dyn Gate,
    me: i64,
    id: i64,
    view: &View,
    ask: &Ask,
) -> Result<Folder> {
    folder(db, &Ctx::person(me, gate), Which::Ids(&[id]), view, ask).await
}

async fn folder(
    db: &Db,
    ctx: &Ctx<'_>,
    which: Which<'_>,
    view: &View,
    ask: &Ask,
) -> Result<Folder> {
    let c = &mut *db.connection().await?;
    let folder = only(find(c, ctx, which).await?)?;
    if !folder.node.is_dir {
        return Err(Error::NotFound);
    }
    let id = folder.node.id;
    let crumbs = paths(c, ctx, &[id]).await?.remove(&id).unwrap_or_default();
    let entries = list(c, ctx, Of::Folder(id), view, ask).await?;
    Ok(Folder {
        folder,
        crumbs,
        entries,
    })
}
