use acloud_core::capabilities::{
    CallBlobs, Capabilities, FolderGrant, Invocation, Keep, PluginEntry,
};
use acloud_runtime::{Fault, FaultKind, Val};

use crate::blobs::shown;
use crate::convert::{malformed, optional, optional_text, record, string, text};
use crate::fault;

pub(crate) struct Call<'a> {
    pub(crate) capabilities: &'a Capabilities,
    pub(crate) invocation: &'a Invocation,
    pub(crate) blobs: &'a mut CallBlobs,
    pub(crate) in_transaction: bool,
}

fn entry(found: PluginEntry) -> Val {
    let kind = if found.is_folder { "folder" } else { "file" };
    record(vec![
        ("id", string(found.id.to_string())),
        ("kind", Val::Enum(kind.to_owned())),
        ("name", string(found.name)),
        ("media-type", string(found.media_type)),
        ("size", Val::U64(found.size)),
        ("version", string(found.version)),
        ("changed-at", Val::S64(found.changed_at)),
        ("writable", Val::Bool(found.writable)),
    ])
}

fn grants(found: Vec<FolderGrant>, next: Option<String>) -> Val {
    let found = found
        .into_iter()
        .map(|grant| {
            record(vec![
                ("folder", entry(grant.folder)),
                ("person", string(grant.person.to_string())),
                ("since", Val::S64(grant.since)),
            ])
        })
        .collect();
    record(vec![
        ("grants", Val::List(found)),
        ("next", optional(next.map(string))),
    ])
}

fn kept(name: &str) -> Result<Keep, Fault> {
    match name {
        "version" => Ok(Keep::Version),
        "running" => Ok(Keep::Running),
        _ => Err(malformed()),
    }
}

impl Call<'_> {
    pub(crate) async fn run(self, function: &str, args: &[Val]) -> Result<Option<Val>, Fault> {
        let (capabilities, invocation) = (self.capabilities, self.invocation);
        let answer = match (function, args) {
            ("get", [id]) => entry(
                capabilities
                    .file_entry(invocation, text(id)?)
                    .await
                    .map_err(fault)?,
            ),
            ("children", [folder, after, Val::U32(limit)]) => {
                let page = (optional_text(after)?, *limit);
                let found = capabilities
                    .file_children(invocation, optional_text(folder)?, page)
                    .await
                    .map_err(fault)?;
                record(vec![
                    (
                        "entries",
                        Val::List(found.entries.into_iter().map(entry).collect()),
                    ),
                    ("next", optional(found.next.map(string))),
                ])
            }
            ("granted", [after, Val::U32(limit)]) => {
                let (found, next) = capabilities
                    .folder_grants(invocation, optional_text(after)?, *limit)
                    .await
                    .map_err(fault)?;
                grants(found, next)
            }
            ("open", [id]) => shown(
                capabilities
                    .open_file(invocation, text(id)?, self.blobs)
                    .await
                    .map_err(fault)?,
            ),
            _ => return self.write(function, args).await,
        };
        Ok(Some(answer))
    }

    async fn write(self, function: &str, args: &[Val]) -> Result<Option<Val>, Fault> {
        if self.in_transaction {
            return Err(Fault::new(FaultKind::Invalid, "not inside a transaction"));
        }
        let (capabilities, invocation) = (self.capabilities, self.invocation);
        let written = match (function, args) {
            ("create", [folder, name, content]) => {
                let place = (text(folder)?, text(name)?);
                capabilities
                    .create_file(invocation, place, text(content)?, self.blobs)
                    .await
            }
            ("replace", [id, content, expected, Val::Enum(keep)]) => {
                let change = (text(content)?, text(expected)?, kept(keep)?);
                capabilities
                    .replace_file(invocation, text(id)?, change, self.blobs)
                    .await
            }
            _ => return Err(malformed()),
        };
        written.map(entry).map(Some).map_err(fault)
    }
}
