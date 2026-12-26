use std::collections::HashMap;

use acloud_base::{Ask, Ctx, Keys, Page, Place, Result, Tx, only};
use acloud_files::blobs::StoredBlob;
use acloud_files::{
    self as files, Clash, Crumb, Entry, Of, Relocation, Search, To, Usage, View, Which, Within,
    Written, versions,
};

use crate::Cloud;

const PAGE: u16 = 2000;

#[derive(Clone, Debug, Default)]
pub enum Condition {
    #[default]
    None,
    MustNotExist,
    EtagIs(String),
}

#[derive(Clone, Debug)]
pub struct Put {
    pub parent_id: i64,
    pub name: String,
    pub blob: StoredBlob,
    pub mtime: Option<i64>,
    pub condition: Condition,
    pub checksum: Option<String>,
}

impl Put {
    pub fn new(parent_id: i64, name: impl Into<String>, blob: StoredBlob) -> Self {
        Self {
            parent_id,
            name: name.into(),
            blob,
            mtime: None,
            condition: Condition::None,
            checksum: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Target {
    pub parent_id: i64,
    pub name: String,
    pub is_overwrite: bool,
}

#[derive(Clone)]
pub struct Filing(Cloud);

impl Cloud {
    pub fn files(&self) -> Filing {
        Filing(self.clone())
    }
}

impl Filing {
    fn ctx(&self, person: i64) -> Ctx<'_> {
        Ctx::person(person, &self.0.iam)
    }

    async fn one(&self, person: i64, which: Which<'_>) -> Result<Entry> {
        let mut c = self.0.base.connection().await?;
        only(files::find(&mut c, &self.ctx(person), which).await?)
    }

    pub async fn root(&self, person: i64) -> Result<Entry> {
        self.one(person, Which::Path(&[])).await
    }

    pub async fn find(&self, person: i64, node: i64) -> Result<Entry> {
        self.one(person, Which::Ids(&[node])).await
    }

    pub async fn resolve(&self, person: i64, path: &[String]) -> Result<Entry> {
        self.one(person, Which::Path(path)).await
    }

    pub async fn list(&self, person: i64, of: Of<'_>, most: Option<u16>) -> Result<Vec<Entry>> {
        let mut c = self.0.base.connection().await?;
        let ctx = self.ctx(person);
        let mut ask = Ask::first(most.unwrap_or(PAGE));
        let mut found = Vec::new();
        loop {
            let page = files::list(&mut c, &ctx, of, &View::default(), &ask).await?;
            found.extend(page.items);
            let Some(next) = page.next.filter(|_| most.is_none()) else {
                return Ok(found);
            };
            ask.from = Place::After(next);
        }
    }

    pub async fn children(&self, person: i64, folder: i64) -> Result<Vec<Entry>> {
        self.list(person, Of::Folder(folder), None).await
    }

    pub async fn recent(&self, person: i64, most: u16) -> Result<Vec<Entry>> {
        self.list(person, Of::Recent, Some(most)).await
    }

    pub async fn starred(&self, person: i64) -> Result<Vec<Entry>> {
        self.list(person, Of::Starred, None).await
    }

    pub async fn shared_with(&self, person: i64) -> Result<Vec<Entry>> {
        self.list(person, Of::Shared, None).await
    }

    pub async fn trashed(&self, person: i64) -> Result<Vec<Entry>> {
        self.list(person, Of::Trashed, None).await
    }

    pub async fn search(&self, person: i64, text: &str, most: u16) -> Result<Vec<Entry>> {
        self.search_in(person, text, most, Within::Everything).await
    }

    pub async fn search_in(
        &self,
        person: i64,
        text: &str,
        most: u16,
        within: Within,
    ) -> Result<Vec<Entry>> {
        let search = Search {
            text,
            within,
            is_dir: None,
            types: &[],
        };
        self.list(person, Of::Matching(&search), Some(most)).await
    }

    pub async fn window(
        &self,
        person: i64,
        folder: i64,
        view: &View,
        ask: &Ask,
    ) -> Result<Page<Entry>> {
        let mut c = self.0.base.connection().await?;
        files::list(&mut c, &self.ctx(person), Of::Folder(folder), view, ask).await
    }

    pub async fn select(&self, person: i64, folder: i64, view: &View) -> Result<Vec<i64>> {
        let mut c = self.0.base.connection().await?;
        files::select(&mut c, &self.ctx(person), Of::Folder(folder), view).await
    }

    pub async fn paths(&self, person: i64, nodes: &[i64]) -> Result<HashMap<i64, Vec<Crumb>>> {
        let mut c = self.0.base.connection().await?;
        files::paths(&mut c, &self.ctx(person), nodes).await
    }

    pub async fn crumbs(&self, person: i64, node: i64) -> Result<Vec<Crumb>> {
        let mut paths = self.paths(person, &[node]).await?;
        paths.remove(&node).ok_or(acloud_base::Error::NotFound)
    }

    pub async fn usage(&self, person: i64) -> Result<Usage> {
        let mut c = self.0.base.connection().await?;
        let mut usage = files::usage(&mut c, &[person]).await?;
        usage.remove(&person).ok_or(acloud_base::Error::NotFound)
    }

    pub async fn upload_limit(&self, person: i64, folder: i64) -> Result<Option<i64>> {
        let mut c = self.0.base.connection().await?;
        files::room(&mut c, &self.ctx(person), folder).await
    }

    pub async fn put(&self, person: i64, put: Put) -> Result<Written> {
        self.write(&self.ctx(person), &put, None).await
    }

    pub async fn put_draft(&self, person: i64, put: Put, draft: files::Draft) -> Result<Written> {
        self.write(&self.ctx(person), &put, Some(draft)).await
    }

    pub async fn put_holding(&self, person: i64, put: Put, tokens: &[String]) -> Result<Written> {
        let ctx = Ctx {
            keys: Keys::Tokens(tokens),
            ..self.ctx(person)
        };
        self.write(&ctx, &put, None).await
    }

    async fn write(
        &self,
        ctx: &Ctx<'_>,
        put: &Put,
        draft: Option<files::Draft>,
    ) -> Result<Written> {
        let clash = match put.condition {
            Condition::MustNotExist => Clash::Refuse,
            Condition::None | Condition::EtagIs(_) => Clash::Reuse,
        };
        let condition = match &put.condition {
            Condition::EtagIs(etag) => files::Condition::EtagIs(etag),
            Condition::None | Condition::MustNotExist => files::Condition::None,
        };
        let put = files::Put {
            to: To::Folder {
                id: put.parent_id,
                name: &put.name,
                clash,
            },
            blob: &put.blob,
            mtime: put.mtime,
            checksum: put.checksum.as_deref(),
            condition,
            draft,
        };
        let mut tx = self.0.base.begin();
        let written = files::put(&mut tx, ctx, &put).await?;
        done(tx, written).await
    }

    pub async fn save_node(
        &self,
        person: i64,
        node: i64,
        blob: StoredBlob,
        etag: &str,
        draft: Option<files::Draft>,
    ) -> Result<Written> {
        let put = files::Put {
            to: To::File(node),
            blob: &blob,
            mtime: None,
            checksum: None,
            condition: files::Condition::EtagIs(etag),
            draft,
        };
        let mut tx = self.0.base.begin();
        let written = files::put(&mut tx, &self.ctx(person), &put).await?;
        done(tx, written).await
    }

    pub async fn create_dir(&self, person: i64, below: i64, name: &str) -> Result<Entry> {
        let mut tx = self.0.base.begin();
        let ctx = self.ctx(person);
        let paths = [vec![name.to_owned()]];
        let made = files::create_folders(&mut tx, &ctx, below, &paths, Clash::Refuse).await?;
        done(tx, only(made)?).await
    }

    async fn placed(
        &self,
        person: i64,
        node: i64,
        target: &Target,
        how: Relocation,
    ) -> Result<Written> {
        let target = files::Target {
            folder: target.parent_id,
            name: Some(&target.name),
            is_overwrite: target.is_overwrite,
        };
        let mut tx = self.0.base.begin();
        let placed = files::relocate(&mut tx, &self.ctx(person), &[node], &target, how).await?;
        done(tx, only(placed)?).await
    }

    pub async fn relocate(&self, person: i64, node: i64, target: Target) -> Result<Written> {
        self.placed(person, node, &target, Relocation::Move).await
    }

    pub async fn copy(&self, person: i64, node: i64, target: Target) -> Result<Written> {
        self.placed(person, node, &target, Relocation::Copy).await
    }

    pub async fn set_mtime(&self, person: i64, node: i64, mtime: i64) -> Result<Entry> {
        let mut tx = self.0.base.begin();
        let touched = files::touch(&mut tx, &self.ctx(person), &[node], mtime).await?;
        done(tx, only(touched)?).await
    }

    pub async fn set_starred(&self, person: i64, node: i64, is_starred: bool) -> Result<()> {
        let mut tx = self.0.base.begin();
        files::set_my_stars(&mut tx, &self.ctx(person), &[node], is_starred).await?;
        tx.commit().await
    }

    pub async fn trash(&self, person: i64, node: i64) -> Result<()> {
        let mut tx = self.0.base.begin();
        files::trash(&mut tx, &self.ctx(person), &[node]).await?;
        tx.commit().await
    }

    pub async fn restore(&self, person: i64, node: i64) -> Result<Entry> {
        let mut tx = self.0.base.begin();
        let restored = files::restore(&mut tx, &self.ctx(person), &[node]).await?;
        done(tx, only(restored)?).await
    }

    pub async fn purge(&self, person: i64, node: i64) -> Result<()> {
        let mut tx = self.0.base.begin();
        files::purge(&mut tx, &self.ctx(person), &[node]).await?;
        tx.commit().await
    }

    pub async fn empty_trash(&self, person: i64) -> Result<()> {
        let mut tx = self.0.base.begin();
        files::empty_my_trash(&mut tx, &self.ctx(person)).await?;
        tx.commit().await
    }

    pub async fn restore_version(&self, person: i64, version: i64) -> Result<Entry> {
        let mut tx = self.0.base.begin();
        let restored = versions::restore(&mut tx, &self.ctx(person), version).await?;
        done(tx, restored).await
    }
}

async fn done<T>(tx: Tx, value: T) -> Result<T> {
    tx.commit().await?;
    Ok(value)
}
