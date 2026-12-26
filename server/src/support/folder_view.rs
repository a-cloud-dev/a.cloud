use acloud_api as api;
use acloud_base::{Error, Result};
use acloud_core::Cloud;
use acloud_core::files::paging::PageQuery;

use super::entry_scroll::EntryScroll;
use super::views;

pub struct FolderHead {
    pub folder: api::FileEntry,
    pub crumbs: Vec<api::Crumb>,
}

pub async fn folder_head(cloud: &Cloud, user_id: i64, folder_id: i64) -> Result<FolderHead> {
    let folder = cloud.files.find(user_id, folder_id).await?;
    if !folder.node.is_dir {
        return Err(Error::NotFound);
    }
    let crumbs = cloud.files.crumbs_of(user_id, &folder).await?;

    Ok(FolderHead {
        folder: views::file_entry(&folder),
        crumbs: crumbs
            .into_iter()
            .map(|crumb| api::Crumb {
                id: crumb.id,
                name: crumb.name,
            })
            .collect(),
    })
}

pub async fn folder_view(
    cloud: &Cloud,
    user_id: i64,
    folder_id: i64,
    query: &PageQuery,
) -> Result<api::FolderView> {
    let head = folder_head(cloud, user_id, folder_id).await?;
    let window = cloud
        .files
        .children_window(user_id, folder_id, query)
        .await?;

    Ok(api::FolderView {
        folder: head.folder,
        crumbs: head.crumbs,
        entries: views::file_entries(&window.entries),
        total: window.total,
        folders: window.folders,
        next: window.next,
    })
}

pub async fn entry_scroll(
    cloud: &Cloud,
    user_id: i64,
    folder_id: i64,
    query: &PageQuery,
) -> Result<EntryScroll> {
    let window = cloud
        .files
        .children_window(user_id, folder_id, query)
        .await?;

    Ok(EntryScroll::new(
        views::file_entries(&window.entries),
        window.total,
        query.after.clone(),
        window.next,
    ))
}
