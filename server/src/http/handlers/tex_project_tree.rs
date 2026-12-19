use acloud_api::{TexFileRevision, TexProjectFile, TexProjectView};
use acloud_core::files::{Condition, Entry, Permissions, Put};
use acloud_core::iam::catalogue::{OFFICE_EDIT, OFFICE_VIEW};
use acloud_core::iam::{Kind, Resource};
use acloud_core::{Cloud, Error};
use tokio::io::AsyncReadExt;

use crate::http::{Failure, Result};
use crate::support::views;

const MAX_FILE_BYTES: i64 = 1_048_576;
const MAX_PROJECT_BYTES: i64 = 8_388_608;
const MAX_FILES: usize = 128;
const MAX_DEPTH: usize = 12;
const ALLOWED_EXTENSIONS: [&str; 8] = [
    ".tex", ".ltx", ".bib", ".cls", ".sty", ".bst", ".def", ".txt",
];

pub(super) struct Project {
    pub(super) id: i64,
    pub(super) name: String,
    pub(super) entry: Entry,
}

pub(super) fn resource(id: i64) -> Resource {
    Resource {
        kind: Kind::Node,
        id,
    }
}

pub(super) fn is_project_text_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ALLOWED_EXTENSIONS
        .iter()
        .any(|ext| lower.ends_with(ext) && lower.len() > ext.len())
}

pub(super) fn segments(path: &str) -> Option<Vec<&str>> {
    let parts: Vec<_> = path.split('/').collect();
    if parts.is_empty() || parts.len() > MAX_DEPTH {
        return None;
    }
    let last = *parts.last()?;
    if !is_project_text_file(last) {
        return None;
    }
    if parts.iter().any(|part| {
        part.trim().is_empty()
            || *part == "."
            || *part == ".."
            || part.len() > 250
            || part.contains(['\\', ':'])
            || part.chars().any(char::is_control)
    }) {
        return None;
    }
    Some(parts)
}

pub(super) async fn ensure_folders(
    cloud: &Cloud,
    user: i64,
    root_id: i64,
    folders: &[&str],
) -> Result<i64> {
    let mut parent = root_id;
    for folder in folders {
        cloud
            .iam
            .require(user, OFFICE_EDIT, resource(parent))
            .await?;
        let found = cloud
            .files
            .children(user, parent)
            .await?
            .into_iter()
            .find(|child| child.node.name == *folder && !child.is_mount);
        let child = match found {
            Some(child) if child.node.is_dir => child,
            Some(_) => return Err(Failure::invalid("path", "invalid_path")),
            None => cloud.files.create_dir(user, parent, folder).await?,
        };
        parent = child.node.id;
    }
    Ok(parent)
}

pub(super) async fn resolve_file(
    cloud: &Cloud,
    user: i64,
    project_id: i64,
    parts: &[&str],
) -> Result<Entry> {
    let (filename, folders) = parts
        .split_last()
        .ok_or_else(|| Failure::invalid("path", "invalid_path"))?;
    let mut parent = project_id;
    for folder in folders {
        let dir = cloud
            .files
            .children(user, parent)
            .await?
            .into_iter()
            .find(|child| child.node.name == *folder && child.node.is_dir && !child.is_mount)
            .ok_or(Error::NotFound)?;
        parent = dir.node.id;
    }
    let file = cloud
        .files
        .children(user, parent)
        .await?
        .into_iter()
        .find(|child| child.node.name == *filename && !child.node.is_dir && !child.is_mount)
        .ok_or(Error::NotFound)?;
    Ok(file)
}

pub(super) async fn create(
    cloud: &Cloud,
    user: i64,
    parent: i64,
    name: &str,
    bytes: &[u8],
) -> Result<Entry> {
    let limit = cloud.files.upload_limit(user, parent).await?;
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(
        bytes::Bytes::copy_from_slice(bytes),
    )]);
    let blob = cloud.files.blobs().store(stream, limit).await?;
    let put = Put {
        condition: Condition::MustNotExist,
        ..Put::new(parent, name.to_owned(), blob)
    };
    Ok(cloud.files.put(user, put).await?.entry)
}

pub(super) async fn project_of(cloud: &Cloud, user: i64, entry: &Entry) -> Result<Option<Project>> {
    if !is_project_text_file(&entry.node.name) {
        return Ok(None);
    }
    let root = cloud.files.root(user).await?;
    let crumbs = cloud.files.crumbs_of(user, entry).await?;
    if crumbs.last().map(|c| c.name.as_str()) != Some(entry.node.name.as_str()) {
        return Ok(None);
    }
    let project_id = if crumbs.len() >= 4 && crumbs[0].id == root.node.id && crumbs[1].name == "TeX"
    {
        let tex = cloud.files.find(user, crumbs[1].id).await?;
        if tex.is_mount || tex.node.owner_id != user || !tex.node.is_dir {
            return Ok(None);
        }
        crumbs[2].id
    } else if crumbs.len() >= 2 && crumbs[0].id != root.node.id {
        crumbs[0].id
    } else {
        return Ok(None);
    };
    let project = cloud.files.find(user, project_id).await?;
    if project.is_mount || !project.node.is_dir || !project.permissions.allows(Permissions::READ) {
        return Ok(None);
    }
    let has_main = cloud
        .files
        .children(user, project.node.id)
        .await?
        .iter()
        .any(|child| !child.is_mount && !child.node.is_dir && child.node.name == "main.tex");
    if !has_main {
        return Ok(None);
    }
    Ok(Some(Project {
        id: project.node.id,
        name: project.node.name.clone(),
        entry: project,
    }))
}

async fn read_project_file(
    cloud: &Cloud,
    user: i64,
    entry: Entry,
    path: String,
    total: &mut i64,
    count: usize,
) -> Result<TexProjectFile> {
    cloud
        .iam
        .require(user, OFFICE_VIEW, resource(entry.node.id))
        .await?;
    *total = total.saturating_add(entry.node.size);
    if entry.node.size > MAX_FILE_BYTES || *total > MAX_PROJECT_BYTES || count >= MAX_FILES {
        return Err(Failure::invalid("path", "project_too_large"));
    }
    let blob = entry.node.blob.as_deref().ok_or(Error::NotFound)?;
    let mut reader = cloud
        .files
        .blobs()
        .open_blob(blob)
        .await?
        .take((MAX_FILE_BYTES + 1) as u64);
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).await.map_err(Error::from)?;
    if bytes.len() > MAX_FILE_BYTES as usize {
        return Err(Failure::invalid("path", "project_too_large"));
    }
    let text = String::from_utf8(bytes).map_err(|_| Failure::invalid("path", "invalid_utf8"))?;
    let can_edit = entry.permissions.allows(Permissions::UPDATE)
        && cloud
            .iam
            .decide(user, OFFICE_EDIT, resource(entry.node.id))
            .await?
            .allowed
        && !cloud.files.is_locked_for(user, entry.node.id).await?;
    Ok(TexProjectFile {
        id: entry.node.id,
        path,
        revision: entry.node.etag,
        can_edit,
        text,
    })
}

pub(super) async fn view(cloud: &Cloud, user: i64, project: &Project) -> Result<TexProjectView> {
    let mut files = Vec::new();
    let mut pending = vec![(project.id, String::new(), 0usize)];
    let mut total = 0i64;
    let mut visited = 0usize;
    while let Some((id, prefix, depth)) = pending.pop() {
        for entry in cloud.files.children(user, id).await? {
            visited += 1;
            if visited > MAX_FILES * 8 || depth >= MAX_DEPTH {
                return Err(Failure::invalid("path", "project_too_large"));
            }
            if entry.is_mount || !entry.permissions.allows(Permissions::READ) {
                continue;
            }
            let path = format!("{prefix}{}", entry.node.name);
            if entry.node.is_dir {
                pending.push((entry.node.id, format!("{path}/"), depth + 1));
            } else if is_project_text_file(&entry.node.name) {
                files.push(
                    read_project_file(cloud, user, entry, path, &mut total, files.len()).await?,
                );
            }
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(TexProjectView {
        name: project.name.clone(),
        project_entry: Some(views::file_entry(&project.entry)),
        files,
    })
}

pub(super) async fn revisions(
    cloud: &Cloud,
    user: i64,
    project_id: i64,
) -> Result<Vec<TexFileRevision>> {
    let mut out = Vec::new();
    let mut pending = vec![(project_id, String::new(), 0usize)];
    let mut visited = 0usize;
    while let Some((id, prefix, depth)) = pending.pop() {
        for entry in cloud.files.children(user, id).await? {
            visited += 1;
            if visited > MAX_FILES * 8 || depth >= MAX_DEPTH {
                break;
            }
            if entry.is_mount || !entry.permissions.allows(Permissions::READ) {
                continue;
            }
            let path = format!("{prefix}{}", entry.node.name);
            if entry.node.is_dir {
                pending.push((entry.node.id, format!("{path}/"), depth + 1));
            } else if is_project_text_file(&entry.node.name) {
                out.push(TexFileRevision {
                    path,
                    revision: entry.node.etag,
                });
            }
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

pub(super) async fn require_editable_project(cloud: &Cloud, user: i64, id: i64) -> Result<Project> {
    let entry = cloud.files.find(user, id).await?;
    cloud.iam.require(user, OFFICE_EDIT, resource(id)).await?;
    let project = project_of(cloud, user, &entry)
        .await?
        .ok_or(Error::NotFound)?;
    cloud
        .iam
        .require(user, OFFICE_EDIT, resource(project.id))
        .await?;
    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_relative_tex_project_files() {
        for valid in [
            "sections/introduction.tex",
            "references.bib",
            "packages/siunitx.sty",
            "journal.cls",
            "notes.txt",
        ] {
            assert!(segments(valid).is_some(), "{valid} should be valid");
        }
        for invalid in [
            "../secret.tex",
            "/a.tex",
            "a//b.tex",
            "a\\b.tex",
            "x.sh",
            ".tex",
            ".bib",
            "C:/a.tex",
        ] {
            assert!(segments(invalid).is_none(), "{invalid} should be rejected");
        }
    }
}
