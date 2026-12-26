use acloud_core::files::Entry;
use acloud_core::properties::DeadProperty;

use crate::files_row_extras::{lock_discovery, write_dead_property};
use crate::permissions::{dav_permissions, share_permissions};

use crate::date::{http_date, iso_date};
use crate::headers::file_id;
use crate::path::encode_segment;
use crate::props::Known;
use crate::render::{Ctx, Resource};
use crate::xml::write::{escape_into, int_element, raw_element, text_element};

const DIRECTORY_MIME: &str = "httpd/unix-directory";
const UNLIMITED: i64 = -3;
const SUPPORTED_LOCK: &str = "<d:supportedlock><d:lockentry><d:lockscope><d:exclusive/></d:lockscope><d:locktype><d:write/></d:locktype></d:lockentry><d:lockentry><d:lockscope><d:shared/></d:lockscope><d:locktype><d:write/></d:locktype></d:lockentry></d:supportedlock>";
const PREVIEW_MIMES: [&str; 6] = [
    "image/jpeg",
    "image/png",
    "image/gif",
    "image/webp",
    "image/bmp",
    "image/tiff",
];

pub(crate) const NO_DEAD: &[DeadProperty] = &[];

pub(crate) struct FileRow<'a> {
    pub dead: &'a [DeadProperty],
    pub entry: &'a Entry,
    pub prefix: &'a str,
    pub name: &'a str,
    pub counts: Option<(usize, usize)>,
}

pub(crate) fn content_type(entry: &Entry) -> &str {
    if entry.node.is_dir {
        DIRECTORY_MIME
    } else {
        &entry.node.mime
    }
}

fn mount_type(entry: &Entry) -> &'static str {
    match (entry.is_mount, entry.team_id) {
        (true, Some(_)) => "group",
        (true, None) => "shared",
        _ => "",
    }
}

fn has_preview(entry: &Entry) -> bool {
    entry.node.blob.is_some() && PREVIEW_MIMES.contains(&entry.node.mime.as_str())
}

impl FileRow<'_> {
    fn standard(&self, prop: Known, ctx: &Ctx<'_>, out: &mut String) -> bool {
        let node = &self.entry.node;
        match prop {
            Known::ResourceType if node.is_dir => {
                raw_element(out, "d:resourcetype", "<d:collection/>");
            }
            Known::ResourceType => out.push_str("<d:resourcetype/>"),
            Known::ContentLength if !node.is_dir => {
                int_element(out, "d:getcontentlength", node.size)
            }
            Known::ContentType => text_element(out, "d:getcontenttype", content_type(self.entry)),
            Known::ETag => {
                out.push_str("<d:getetag>\"");
                escape_into(out, &node.etag);
                out.push_str("\"</d:getetag>");
            }
            Known::LastModified => text_element(out, "d:getlastmodified", &http_date(node.mtime)),
            Known::CreationDate => text_element(out, "d:creationdate", &iso_date(node.created_at)),
            Known::DisplayName => text_element(out, "d:displayname", self.name_for_display()),
            Known::SupportedLock => out.push_str(SUPPORTED_LOCK),
            Known::LockDiscovery => lock_discovery(self, ctx, out),
            _ => return false,
        }
        true
    }

    fn name_for_display(&self) -> &str {
        &self.entry.name
    }

    fn quota(&self, prop: Known, ctx: &Ctx<'_>, out: &mut String) -> bool {
        if !self.entry.node.is_dir {
            return false;
        }
        match prop {
            Known::QuotaUsed => int_element(out, "d:quota-used-bytes", self.entry.node.size),
            Known::QuotaAvailable => {
                let available = ctx.usage.map_or(UNLIMITED, |usage| {
                    usage
                        .quota
                        .map_or(UNLIMITED, |quota| (quota - usage.used).max(0))
                });
                int_element(out, "d:quota-available-bytes", available);
            }
            _ => return false,
        }
        true
    }

    fn owncloud(&self, prop: Known, ctx: &Ctx<'_>, out: &mut String) -> bool {
        let entry = self.entry;
        match prop {
            Known::Id => text_element(out, "oc:id", &file_id(entry.node.id, ctx.instance)),
            Known::FileId => int_element(out, "oc:fileid", entry.node.id),
            Known::Permissions => text_element(out, "oc:permissions", &dav_permissions(entry)),
            Known::Size => int_element(out, "oc:size", entry.node.size),
            Known::Favorite => {
                text_element(out, "oc:favorite", if entry.is_starred { "1" } else { "0" })
            }
            Known::OwnerId => text_element(out, "oc:owner-id", &entry.owner_username),
            Known::OwnerDisplayName => {
                text_element(out, "oc:owner-display-name", &entry.owner_name)
            }
            Known::ShareTypes if entry.is_shared => {
                raw_element(out, "oc:share-types", "<oc:share-type>0</oc:share-type>");
            }
            Known::ShareTypes => out.push_str("<oc:share-types/>"),
            Known::Checksums => match &entry.node.checksum {
                Some(checksum) => {
                    out.push_str("<oc:checksums><oc:checksum>");
                    escape_into(out, checksum);
                    out.push_str("</oc:checksum></oc:checksums>");
                }
                None => return false,
            },
            Known::SharePermissions => {
                int_element(
                    out,
                    "ocs:share-permissions",
                    i64::from(share_permissions(entry)),
                );
            }
            _ => return false,
        }
        true
    }

    fn nextcloud(&self, prop: Known, out: &mut String) -> bool {
        let node = &self.entry.node;
        match prop {
            Known::HasPreview => {
                text_element(
                    out,
                    "nc:has-preview",
                    if has_preview(self.entry) {
                        "true"
                    } else {
                        "false"
                    },
                );
            }
            Known::MountType => {
                text_element(out, "nc:mount-type", mount_type(self.entry));
            }
            Known::GroupFolderId => match self.entry.team_id {
                Some(id) => int_element(out, "nc:group-folder-id", id),
                None => return false,
            },
            Known::IsEncrypted if node.is_dir => text_element(out, "nc:is-encrypted", "0"),
            Known::CreationTime => int_element(out, "nc:creation_time", node.created_at),
            Known::UploadTime if !node.is_dir => int_element(out, "nc:upload_time", node.mtime),
            Known::FolderCount => {
                return self.count(out, "nc:contained-folder-count", |counts| counts.0);
            }
            Known::FileCount => {
                return self.count(out, "nc:contained-file-count", |counts| counts.1);
            }
            _ => return false,
        }
        true
    }

    fn count(&self, out: &mut String, tag: &str, pick: impl Fn((usize, usize)) -> usize) -> bool {
        match self.counts {
            Some(counts) => {
                int_element(out, tag, i64::try_from(pick(counts)).unwrap_or(i64::MAX));
                true
            }
            None => false,
        }
    }
}

impl Resource for FileRow<'_> {
    fn write_href(&self, out: &mut String) {
        out.push_str(self.prefix);
        encode_segment(out, self.name);
        if self.entry.node.is_dir && !self.name.is_empty() {
            out.push('/');
        }
    }

    fn write_dead(&self, namespace: &str, name: &str, out: &mut String) -> bool {
        match self
            .dead
            .iter()
            .find(|property| property.namespace == namespace && property.name == name)
        {
            Some(property) => {
                write_dead_property(out, property, false);
                true
            }
            None => false,
        }
    }

    fn write_all_dead(&self, out: &mut String, names_only: bool) {
        for property in self.dead {
            write_dead_property(out, property, names_only);
        }
    }

    fn write_prop(&self, prop: Known, ctx: &Ctx<'_>, out: &mut String) -> bool {
        match prop {
            Known::QuotaUsed | Known::QuotaAvailable => self.quota(prop, ctx, out),
            Known::Id
            | Known::FileId
            | Known::Permissions
            | Known::Size
            | Known::Favorite
            | Known::OwnerId
            | Known::OwnerDisplayName
            | Known::ShareTypes
            | Known::Checksums
            | Known::SharePermissions => self.owncloud(prop, ctx, out),
            Known::HasPreview
            | Known::MountType
            | Known::GroupFolderId
            | Known::IsEncrypted
            | Known::CreationTime
            | Known::UploadTime
            | Known::FolderCount
            | Known::FileCount => self.nextcloud(prop, out),
            _ => self.standard(prop, ctx, out),
        }
    }
}

#[cfg(test)]
pub(crate) fn sample_entry(is_dir: bool) -> Entry {
    tests::sample(is_dir, 31)
}

#[cfg(test)]
mod tests {
    use acloud_core::files::{Node, Permissions};

    use super::*;

    pub(crate) fn sample(is_dir: bool, bits: i32) -> Entry {
        Entry {
            node: Node {
                id: 7,
                owner_id: 1,
                parent_id: Some(1),
                name: "a b".to_owned(),
                is_dir,
                size: 12,
                mime: if is_dir { DIRECTORY_MIME } else { "text/plain" }.to_owned(),
                blob: (!is_dir).then(|| "0".repeat(64)),
                etag: "abc".to_owned(),
                mtime: 1_136_214_245,
                created_at: 0,
                trashed_at: None,
                checksum: None,
                modified_by: None,
            },
            name: "a b".to_owned(),
            permissions: Permissions::from_bits(bits),
            owner_username: "alice".to_owned(),
            owner_name: "Alice <A>".to_owned(),
            modified_by_name: None,
            modified_by_username: None,
            is_mount: false,
            is_starred: true,
            is_shared: false,
            has_preview: false,
            team_id: None,
        }
    }

    fn render(entry: &Entry, prop: Known) -> Option<String> {
        let row = FileRow {
            dead: NO_DEAD,
            entry,
            prefix: "/p/",
            name: &entry.name,
            counts: None,
        };
        let ctx = Ctx::new("ocx", None);
        let mut out = String::new();
        row.write_prop(prop, &ctx, &mut out).then_some(out)
    }

    #[test]
    fn renders_core_properties() {
        let file = sample(false, 31);
        assert_eq!(
            render(&file, Known::ETag).unwrap(),
            "<d:getetag>\"abc\"</d:getetag>"
        );
        assert_eq!(
            render(&file, Known::Id).unwrap(),
            "<oc:id>00000007ocx</oc:id>"
        );
        assert_eq!(
            render(&file, Known::ContentLength).unwrap(),
            "<d:getcontentlength>12</d:getcontentlength>"
        );
        assert_eq!(
            render(&file, Known::OwnerDisplayName).unwrap(),
            "<oc:owner-display-name>Alice &lt;A&gt;</oc:owner-display-name>"
        );
        assert_eq!(
            render(&file, Known::Favorite).unwrap(),
            "<oc:favorite>1</oc:favorite>"
        );
        assert_eq!(
            render(&file, Known::LastModified).unwrap(),
            "<d:getlastmodified>Mon, 02 Jan 2006 15:04:05 GMT</d:getlastmodified>"
        );
        assert_eq!(
            render(&file, Known::ResourceType).unwrap(),
            "<d:resourcetype/>"
        );
    }

    #[test]
    fn checksums_render_only_when_stored_and_locks_are_fake() {
        let mut file = sample(false, 31);
        assert!(render(&file, Known::Checksums).is_none());
        file.node.checksum = Some("SHA1:abc".to_owned());
        assert_eq!(
            render(&file, Known::Checksums).unwrap(),
            "<oc:checksums><oc:checksum>SHA1:abc</oc:checksum></oc:checksums>"
        );
        assert_eq!(
            render(&file, Known::LockDiscovery).unwrap(),
            "<d:lockdiscovery/>"
        );
        assert!(
            render(&file, Known::SupportedLock)
                .unwrap()
                .contains("<d:exclusive/>")
        );
    }

    #[test]
    fn directories_hide_file_only_props_and_show_quota() {
        let dir = sample(true, 31);
        assert!(render(&dir, Known::ContentLength).is_none());
        assert_eq!(
            render(&dir, Known::ResourceType).unwrap(),
            "<d:resourcetype><d:collection/></d:resourcetype>"
        );
        assert_eq!(
            render(&dir, Known::QuotaAvailable).unwrap(),
            "<d:quota-available-bytes>-3</d:quota-available-bytes>"
        );
        assert!(render(&sample(false, 31), Known::QuotaUsed).is_none());
        assert!(render(&dir, Known::FolderCount).is_none());
    }

    #[test]
    fn href_is_encoded_and_directories_end_with_a_slash() {
        let dir = sample(true, 31);
        let row = FileRow {
            dead: NO_DEAD,
            entry: &dir,
            prefix: "/p/",
            name: &dir.name,
            counts: None,
        };
        let mut out = String::new();
        row.write_href(&mut out);
        assert_eq!(out, "/p/a%20b/");
        let root = FileRow {
            dead: NO_DEAD,
            entry: &dir,
            prefix: "/p/",
            name: "",
            counts: None,
        };
        let mut out = String::new();
        root.write_href(&mut out);
        assert_eq!(out, "/p/");
    }
}
