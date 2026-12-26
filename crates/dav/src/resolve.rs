use acloud_base::Error;
use acloud_core::files::Entry;

use crate::error::DavError;
use crate::state::Call;

pub(crate) async fn entry_at(call: &Call, segments: &[String]) -> Result<Entry, DavError> {
    let files = &call.cloud().files;
    let entry = if segments.is_empty() {
        files.root(call.user_id()).await?
    } else {
        files.resolve(call.user_id(), segments).await?
    };
    Ok(entry)
}

pub(crate) async fn find(call: &Call, segments: &[String]) -> Result<Option<Entry>, DavError> {
    match entry_at(call, segments).await {
        Ok(entry) => Ok(Some(entry)),
        Err(error) if error.status() == axum::http::StatusCode::NOT_FOUND => Ok(None),
        Err(error) => Err(error),
    }
}

pub(crate) async fn parent_dir(call: &Call, segments: &[String]) -> Result<Entry, DavError> {
    let parent = find(call, segments)
        .await?
        .ok_or_else(|| DavError::conflict("Parent node does not exist"))?;
    if parent.node.is_dir {
        Ok(parent)
    } else {
        Err(DavError::conflict("Parent node is not a directory"))
    }
}

pub(crate) async fn ensure_dirs(call: &Call, segments: &[String]) -> Result<Entry, DavError> {
    let files = call.files();
    let mut current = files.root(call.user_id()).await?;
    for (index, name) in segments.iter().enumerate() {
        current = match find(call, &segments[..=index]).await? {
            Some(existing) if existing.node.is_dir => existing,
            Some(_) => return Err(DavError::conflict("Parent node is not a directory")),
            None => match files
                .create_dir(call.user_id(), current.node.id, name)
                .await
            {
                Ok(created) => created,
                Err(Error::AlreadyExists(_)) => entry_at(call, &segments[..=index]).await?,
                Err(error) => return Err(error.into()),
            },
        };
    }
    Ok(current)
}

pub(crate) fn split_name(segments: &[String]) -> Result<(&[String], &str), DavError> {
    segments
        .split_last()
        .map(|(name, parent)| (parent, name.as_str()))
        .ok_or_else(|| DavError::forbidden("The root folder cannot be changed"))
}

pub(crate) async fn entry_path(call: &Call, entry: &Entry) -> Result<Vec<String>, DavError> {
    let crumbs = call
        .cloud()
        .files
        .crumbs(call.user_id(), entry.node.id)
        .await?;
    let mut names: Vec<String> = crumbs
        .iter()
        .filter(|crumb| crumb.id != entry.node.id && !crumb.name.is_empty())
        .map(|crumb| crumb.name.clone())
        .collect();
    names.push(entry.name.clone());
    Ok(names)
}
