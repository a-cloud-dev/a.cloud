use acloud_base::{Ask, Ctx, Result, only};
use acloud_files::shares::{
    self, Change, Changes, Grantee, Of, Share, Terms, change, list, share, unlock_link, unshare,
};
use acloud_files::{self as files, Crumb, Entry, View, Which, find, paths};

use crate::Cloud;

const PAGE: u16 = 2000;

#[derive(Clone)]
pub struct Sharing(Cloud);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundInLink {
    pub entry: Entry,
    pub crumbs: Vec<Crumb>,
}

impl Cloud {
    pub fn shares(&self) -> Sharing {
        Sharing(self.clone())
    }
}

impl Sharing {
    fn ctx(&self, person: i64) -> Ctx<'_> {
        Ctx::person(person, &self.0.iam)
    }

    async fn listed(&self, person: i64, of: Of<'_>) -> Result<Vec<Share>> {
        let mut c = self.0.base.connection().await?;
        list(&mut c, &self.ctx(person), of).await
    }

    pub async fn create(
        &self,
        person: i64,
        node: i64,
        with: Grantee,
        terms: Terms<'_>,
    ) -> Result<Share> {
        let mut tx = self.0.base.begin();
        let made = share(&mut tx, &self.ctx(person), &[node], &[with], &terms).await?;
        tx.commit().await?;
        only(made)
    }

    pub async fn update(&self, person: i64, id: i64, terms: Terms<'_>) -> Result<Share> {
        let changes = Changes {
            permissions: Some(terms.permissions),
            expires_at: terms.expires_at.map_or(Change::Clear, Change::Set),
            password: terms.password.map_or(Change::Keep, Change::Set),
        };
        let mut tx = self.0.base.begin();
        let changed = change(&mut tx, &self.ctx(person), &[id], &changes).await?;
        tx.commit().await?;
        only(changed)
    }

    pub async fn delete(&self, person: i64, id: i64) -> Result<()> {
        let mut tx = self.0.base.begin();
        unshare(&mut tx, &self.ctx(person), &[id]).await?;
        tx.commit().await
    }

    pub async fn find(&self, person: i64, id: i64) -> Result<Share> {
        only(self.listed(person, Of::Ids(&[id])).await?)
    }

    pub async fn of_node(&self, person: i64, node: i64) -> Result<Vec<Share>> {
        self.listed(person, Of::Nodes(&[node])).await
    }

    pub async fn given_by(&self, person: i64) -> Result<Vec<Share>> {
        self.listed(person, Of::Given).await
    }

    pub async fn received_by(&self, person: i64) -> Result<Vec<Share>> {
        self.listed(person, Of::Received).await
    }

    pub async fn sweep_expired(&self) -> Result<u64> {
        let mut tx = self.0.base.begin();
        let ended = shares::sweep(&mut tx).await?;
        tx.commit().await?;
        Ok(ended)
    }

    pub async fn open_link(&self, token: &str) -> Result<Share> {
        let mut c = self.0.base.connection().await?;
        shares::link(&mut c, &self.0.iam, token).await
    }

    pub async fn verify_link_password(
        &self,
        token: &str,
        password: &str,
        client: &str,
    ) -> Result<()> {
        let opened = unlock_link(&self.0.base, &self.0.iam, token, password, client).await;
        opened.map(|_| ())
    }

    pub async fn link_entry(&self, token: &str, path: &[String]) -> Result<Entry> {
        let link = self.open_link(token).await?;
        let mut c = self.0.base.connection().await?;
        let ctx = Ctx::link(link.id, &self.0.iam);
        only(find(&mut c, &ctx, Which::Path(path)).await?)
    }

    pub async fn link_find(&self, token: &str, node: i64) -> Result<FoundInLink> {
        let mut c = self.0.base.connection().await?;
        let link = shares::link(&mut c, &self.0.iam, token).await?;
        let ctx = Ctx::link(link.id, &self.0.iam);
        let entry = only(find(&mut c, &ctx, Which::Ids(&[node])).await?)?;
        let mut trails = paths(&mut c, &ctx, &[node]).await?;
        let crumbs = trails.remove(&node).unwrap_or_default();
        Ok(FoundInLink { entry, crumbs })
    }

    pub async fn link_children(&self, token: &str, node: i64) -> Result<Vec<Entry>> {
        let mut c = self.0.base.connection().await?;
        let link = shares::link(&mut c, &self.0.iam, token).await?;
        let ctx = Ctx::link(link.id, &self.0.iam);
        let folder = files::Of::Folder(node);
        let page = files::list(&mut c, &ctx, folder, &View::default(), &Ask::first(PAGE)).await?;
        Ok(page.items)
    }
}
