use std::collections::HashMap;

use acloud_base::{Ask, Ctx, Db, Error, Result};
use acloud_files::shares::{self, Grantee, Share, Terms, share};
use acloud_files::{Crumb, Entry, Of, View, list, paths};

pub struct Shown {
    pub shares: Vec<Share>,
    pub entries: HashMap<i64, Entry>,
    pub paths: HashMap<i64, Vec<Crumb>>,
}

pub async fn from_the_web(
    db: &Db,
    ctx: &Ctx<'_>,
    node: i64,
    with: Grantee,
    terms: &Terms<'_>,
) -> Result<Vec<Share>> {
    let mut tx = db.begin();
    let shares = share(&mut tx, ctx, &[node], &[with], terms).await?;
    tx.commit().await?;
    Ok(shares)
}

pub async fn from_a_nextcloud_program(
    db: &Db,
    ctx: &Ctx<'_>,
    path: &[String],
    with: Grantee,
    terms: &Terms<'_>,
) -> Result<Shown> {
    let node = at(db, ctx, path).await?.node.id;
    let mut tx = db.begin();
    let shares = share(&mut tx, ctx, &[node], &[with], terms).await?;
    tx.commit().await?;
    shown(db, ctx, shares).await
}

pub async fn given_by_me(db: &Db, ctx: &Ctx<'_>) -> Result<Shown> {
    let shares = shares::list(&mut *db.connection().await?, ctx, shares::Of::Given).await?;
    shown(db, ctx, shares).await
}

async fn at(db: &Db, ctx: &Ctx<'_>, path: &[String]) -> Result<Entry> {
    let c = &mut *db.connection().await?;
    list(c, ctx, Of::Path(path), &View::default(), &Ask::first(1))
        .await?
        .only()
}

async fn shown(db: &Db, ctx: &Ctx<'_>, shares: Vec<Share>) -> Result<Shown> {
    let c = &mut *db.connection().await?;
    let mut nodes: Vec<i64> = shares.iter().map(|share| share.node_id).collect();
    nodes.sort_unstable();
    nodes.dedup();
    let ask = Ask::first(
        u16::try_from(nodes.len()).map_err(|_| Error::invalid("shares", "too many at once"))?,
    );
    let found = list(c, ctx, Of::Ids(&nodes), &View::default(), &ask).await?;
    Ok(Shown {
        paths: paths(c, ctx, &nodes).await?,
        entries: found
            .items
            .into_iter()
            .map(|entry| (entry.node.id, entry))
            .collect(),
        shares,
    })
}
