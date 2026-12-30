use crate::acloud::platform::files::{self, Keep};
use crate::failed;
use crate::services::{last, remember, shown_blob};

fn shown(entry: &files::Entry) -> String {
    let kind = match entry.kind {
        files::EntryKind::File => "file",
        files::EntryKind::Folder => "folder",
    };
    let writable = if entry.writable { "rw" } else { "ro" };
    format!(
        "{kind}:{}:{}:{}:{}:{writable}",
        entry.id, entry.name, entry.size, entry.version
    )
}

fn page(found: files::EntryPage) -> String {
    let entries: Vec<String> = found.entries.iter().map(shown).collect();
    format!("{}>{}", entries.join(","), found.next.unwrap_or_default())
}

fn grants(found: files::FolderGrantPage) -> String {
    let grants: Vec<String> = found
        .grants
        .iter()
        .map(|grant| format!("{}@{}", grant.folder.name, grant.person))
        .collect();
    grants.join(",")
}

fn some(text: &str) -> Option<&str> {
    Some(text).filter(|text| *text != "-")
}

pub(crate) fn drive(step: &[&str]) -> Option<Result<String, String>> {
    let number = |text: &str| text.parse().unwrap_or_default();
    let number64 = |text: &str| text.parse().unwrap_or_default();
    Some(match step {
        ["file-get", id] => files::get(id)
            .map(|entry| shown(&entry))
            .map_err(errors!(files)),
        ["file-list", folder, after, limit] => {
            files::children(some(folder), some(after), number(limit))
                .map(page)
                .map_err(errors!(files))
        }
        ["file-open", id] => files::open(id)
            .map(|blob| {
                remember(&blob.id);
                shown_blob(blob)
            })
            .map_err(errors!(files)),
        ["file-create", folder, name] => files::create(folder, name, &last())
            .map(|entry| shown(&entry))
            .map_err(errors!(files)),
        ["file-replace", id, version] => files::replace(id, &last(), version, Keep::Version)
            .map(|entry| shown(&entry))
            .map_err(errors!(files)),
        ["file-autosave", id, version] => files::replace(id, &last(), version, Keep::Running)
            .map(|entry| shown(&entry))
            .map_err(errors!(files)),
        ["file-end", id, kept, version] => {
            files::replace_end(id, number64(kept), &last(), version, Keep::Running)
                .map(|entry| shown(&entry))
                .map_err(errors!(files))
        }
        ["file-reading"] => files::reading(None)
            .map(|grant| format!("{:?}:{}", grant.state, grant.kinds.join(",")))
            .map_err(errors!(files)),
        ["file-mine", kind] => files::mine(None, kind, None, 50, false)
            .map(page)
            .map_err(errors!(files)),
        ["file-picture", id] => files::picture(None, id)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .map_err(errors!(files)),
        ["file-granted"] => files::granted(None, 50).map(grants).map_err(errors!(files)),
        _ => return None,
    })
}
