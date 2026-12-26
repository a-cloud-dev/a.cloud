use acloud_api as api;
use acloud_base::{Ask, Ctx, Cursor, Error, Page, Result, only};
use acloud_core::Cloud;
use acloud_files::{Entry, Of, View, Which, find, list, paths};

use super::entry_scroll::EntryScroll;
use super::listing::Listing;
use super::{drive, views};

pub struct FolderHead {
    pub folder: api::FileEntry,
    pub crumbs: Vec<api::Crumb>,
}

async fn read(
    cloud: &Cloud,
    ctx: &Ctx<'_>,
    folder_id: i64,
    wanted: Option<(&View, &Ask)>,
) -> Result<(FolderHead, Option<Page<Entry>>)> {
    let mut c = cloud.base.connection().await?;
    let folder = only(find(&mut c, ctx, Which::Ids(&[folder_id])).await?)?;
    if !folder.node.is_dir {
        return Err(Error::NotFound);
    }
    let mut trails = paths(&mut c, ctx, &[folder_id]).await?;
    let crumbs = trails.remove(&folder_id).ok_or(Error::NotFound)?;
    let head = FolderHead {
        folder: views::file_entry(&folder),
        crumbs: crumbs
            .into_iter()
            .map(|crumb| api::Crumb {
                id: crumb.id,
                name: crumb.name,
            })
            .collect(),
    };
    let page = match wanted {
        Some((view, ask)) => Some(list(&mut c, ctx, Of::Folder(folder_id), view, ask).await?),
        None => None,
    };
    Ok((head, page))
}

pub async fn folder_head(cloud: &Cloud, user_id: i64, folder_id: i64) -> Result<FolderHead> {
    let (head, _) = read(cloud, &drive::person(cloud, user_id), folder_id, None).await?;
    Ok(head)
}

fn cursor_of(page: &Page<Entry>) -> Option<String> {
    page.next.as_ref().map(|Cursor(next)| next.clone())
}

pub async fn folder_view(
    cloud: &Cloud,
    ctx: &Ctx<'_>,
    folder_id: i64,
    listing: &Listing,
) -> Result<api::FolderView> {
    let wanted = (&listing.view()?, &listing.ask());
    let (head, page) = read(cloud, ctx, folder_id, Some(wanted)).await?;
    let page = page.ok_or(Error::NotFound)?;

    Ok(api::FolderView {
        folder: head.folder,
        crumbs: head.crumbs,
        entries: views::file_entries(&page.items),
        total: page.total.unwrap_or_default(),
        next: cursor_of(&page),
    })
}

pub async fn entry_scroll(
    cloud: &Cloud,
    user_id: i64,
    folder_id: i64,
    (view, ask): (&View, &Ask),
    after: Option<String>,
) -> Result<EntryScroll> {
    let mut c = cloud.base.connection().await?;
    let ctx = drive::person(cloud, user_id);
    let page = list(&mut c, &ctx, Of::Folder(folder_id), view, ask).await?;

    Ok(EntryScroll::new(
        views::file_entries(&page.items),
        page.total.unwrap_or_default(),
        after,
        cursor_of(&page),
    ))
}
