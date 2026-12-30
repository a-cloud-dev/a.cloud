use crate::{CallBlobs, FolderGrant, Host, Keep, PluginEntry};
use acloud_rights::Call as Invocation;
use acloud_runtime::{Fault, FaultKind, Val};

use crate::blobs::wire::shown;
use crate::convert::{malformed, optional, optional_text, record, string, text};
use crate::fault;

pub(crate) struct Call<'a> {
    pub(crate) capabilities: &'a Host,
    pub(crate) invocation: &'a Invocation,
    pub(crate) blobs: &'a mut CallBlobs,
    pub(crate) in_transaction: bool,
    pub(crate) answered: &'a mut Option<Vec<u8>>,
}

pub(super) fn micros(seconds: i64) -> Val {
    Val::S64(seconds.saturating_mul(1_000_000))
}

pub(super) fn entry(found: PluginEntry) -> Val {
    let kind = if found.is_folder { "folder" } else { "file" };
    record(vec![
        ("id", string(found.id.to_string())),
        ("kind", Val::Enum(kind.to_owned())),
        ("name", string(found.name)),
        ("media-type", string(found.media_type)),
        ("size", Val::U64(found.size)),
        ("version", string(found.version)),
        ("changed-at", micros(found.changed_at)),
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
                ("since", micros(grant.since)),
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
                    .drive
                    .entry(invocation, text(id)?)
                    .await
                    .map_err(fault)?,
            ),
            ("children", [folder, after, Val::U32(limit)]) => {
                let page = (optional_text(after)?, *limit);
                let found = capabilities
                    .drive
                    .children(invocation, optional_text(folder)?, page)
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
                    .drive
                    .folders(invocation, optional_text(after)?, *limit)
                    .await
                    .map_err(fault)?;
                grants(found, next)
            }
            ("open", [id]) => shown(
                capabilities
                    .drive
                    .open(invocation, text(id)?, self.blobs)
                    .await
                    .map_err(fault)?,
            ),
            ("picture", _) => return self.picture(args).await.map(|()| None),
            ("reading" | "readers" | "mine" | "open-for" | "still" | "changes", _) => {
                return self.of_kind(function, args).await.map(Some);
            }
            _ => return self.write(function, args).await,
        };
        Ok(Some(answer))
    }

    async fn write(self, function: &str, args: &[Val]) -> Result<Option<Val>, Fault> {
        if self.in_transaction {
            return Err(Fault::new(FaultKind::Invalid, "not inside a transaction"));
        }
        let (capabilities, invocation) = (self.capabilities, self.invocation);
        if let ("set-preview", [id, picture, version]) = (function, args) {
            let change = (text(picture)?, text(version)?);
            capabilities
                .drive
                .set_preview(invocation, text(id)?, change, self.blobs)
                .await
                .map_err(fault)?;
            return Ok(None);
        }
        let written = match (function, args) {
            ("create", [folder, name, content]) => {
                let place = (text(folder)?, text(name)?);
                capabilities
                    .drive
                    .create(invocation, place, text(content)?, self.blobs)
                    .await
            }
            ("replace", [id, content, expected, Val::Enum(keep)]) => {
                let change = (text(content)?, text(expected)?, kept(keep)?);
                capabilities
                    .drive
                    .replace(invocation, text(id)?, change, self.blobs)
                    .await
            }
            ("replace-end", [id, Val::U64(start), end, expected, Val::Enum(keep)]) => {
                let change = (*start, text(end)?);
                let terms = (text(expected)?, kept(keep)?);
                capabilities
                    .drive
                    .replace_end(invocation, text(id)?, change, terms, self.blobs)
                    .await
            }
            _ => return Err(malformed()),
        };
        written.map(entry).map(Some).map_err(fault)
    }
}

#[cfg(test)]
mod tests {
    use crate::{FolderGrant, PluginEntry};
    use acloud_runtime::Val;

    use super::{entry, grants};

    fn folder() -> PluginEntry {
        PluginEntry {
            id: 1,
            is_folder: true,
            name: "plans".into(),
            media_type: "httpd/unix-directory".into(),
            size: 0,
            version: "1".into(),
            changed_at: 1_800_000_000,
            writable: false,
        }
    }

    fn field(value: &Val, name: &str) -> Option<Val> {
        let Val::Record(fields) = value else {
            return None;
        };
        let found = fields.iter().find(|(field, _)| field == name);
        found.map(|(_, value)| value.clone())
    }

    #[test]
    fn times_reach_the_plugin_in_microseconds() {
        let grant = FolderGrant {
            folder: folder(),
            person: 1,
            since: 1_800_000_001,
        };
        let Some(Val::List(found)) = field(&grants(vec![grant], None), "grants") else {
            panic!("no grants");
        };

        let changed = field(&entry(folder()), "changed-at");
        let since = found.first().and_then(|first| field(first, "since"));

        assert_eq!(changed, Some(Val::S64(1_800_000_000_000_000)));
        assert_eq!(since, Some(Val::S64(1_800_000_001_000_000)));
    }
}
