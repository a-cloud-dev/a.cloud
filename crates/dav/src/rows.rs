use crate::declared::Declared;
use crate::files_row::FileRow;
use crate::path::encode_segment;
use crate::props::Known;
use crate::render::{Ctx, Resource};
use crate::xml::write::{escape_into, int_element, text_element};

const TRASH_PERMISSIONS: &str = "GD";

pub(crate) struct ChunkRow<'a> {
    pub prefix: &'a str,
    pub name: &'a str,
    pub size: Option<i64>,
}

impl Resource for ChunkRow<'_> {
    fn write_href(&self, out: &mut String) {
        out.push_str(self.prefix);
        encode_segment(out, self.name);
        if self.size.is_none() {
            out.push('/');
        }
    }

    fn write_prop(&self, prop: Known, _: &Ctx<'_>, out: &mut String) -> bool {
        match (prop, self.size) {
            (Known::ResourceType, Some(_)) => out.push_str("<d:resourcetype/>"),
            (Known::ResourceType, None) => {
                out.push_str("<d:resourcetype><d:collection/></d:resourcetype>");
            }
            (Known::ContentLength, Some(size)) => int_element(out, "d:getcontentlength", size),
            (Known::DisplayName, _) => text_element(out, "d:displayname", self.name),
            _ => return false,
        }
        true
    }
}

pub(crate) enum Kind<'a> {
    Collection,
    Principal(&'a str, &'a [Declared]),
}

pub(crate) struct VirtualRow<'a> {
    pub href: &'a str,
    pub name: &'a str,
    pub kind: Kind<'a>,
    pub principal_href: &'a str,
    pub email: Option<&'a str>,
}

impl VirtualRow<'_> {
    fn home_set(&self, out: &mut String, tag: &str, area: &str) {
        out.push('<');
        out.push_str(tag);
        out.push_str("><d:href>/remote.php/dav/");
        out.push_str(area);
        out.push('/');
        encode_segment(out, self.name);
        out.push_str("/</d:href></");
        out.push_str(tag);
        out.push('>');
    }
}

impl VirtualRow<'_> {
    fn home_url(&self, out: &mut String, tag: &str, leaf: &str) {
        out.push('<');
        out.push_str(tag);
        out.push_str("><d:href>/remote.php/dav/calendars/");
        encode_segment(out, self.name);
        out.push('/');
        out.push_str(leaf);
        out.push_str("</d:href></");
        out.push_str(tag);
        out.push('>');
    }
}

impl VirtualRow<'_> {
    fn write_declared(&self, namespace: &str, name: &str, out: &mut String) -> bool {
        let Kind::Principal(_, declared) = self.kind else {
            return false;
        };
        let found = declared.iter().find(|one| one.is(namespace, name));
        found.inspect(|one| out.push_str(&one.element)).is_some()
    }
}

impl Resource for VirtualRow<'_> {
    fn write_dead(&self, namespace: &str, name: &str, out: &mut String) -> bool {
        self.write_declared(namespace, name, out)
    }

    fn write_href(&self, out: &mut String) {
        out.push_str(self.href);
    }

    fn write_prop(&self, prop: Known, _: &Ctx<'_>, out: &mut String) -> bool {
        match (prop, &self.kind) {
            (Known::ResourceType, Kind::Collection) => {
                out.push_str("<d:resourcetype><d:collection/></d:resourcetype>");
            }
            (Known::ResourceType, Kind::Principal(..)) => {
                out.push_str("<d:resourcetype><d:collection/><d:principal/></d:resourcetype>");
            }
            (Known::DisplayName, Kind::Principal(display, _)) => {
                text_element(out, "d:displayname", display);
            }
            (Known::DisplayName, Kind::Collection) => text_element(out, "d:displayname", self.name),
            (Known::CalendarHomeSet, Kind::Principal(..)) => {
                self.home_set(out, "cal:calendar-home-set", "calendars")
            }
            (Known::AddressbookHomeSet, Kind::Principal(..)) => {
                self.home_set(out, "card:addressbook-home-set", "addressbooks/users");
            }
            (Known::CalendarUserAddressSet, Kind::Principal(..)) => {
                out.push_str("<cal:calendar-user-address-set>");
                if let Some(email) = self.email {
                    out.push_str("<d:href>mailto:");
                    escape_into(out, email);
                    out.push_str("</d:href>");
                }
                out.push_str("<d:href>");
                escape_into(out, self.principal_href);
                out.push_str("</d:href></cal:calendar-user-address-set>");
            }
            (Known::ScheduleInboxUrl, Kind::Principal(..)) => {
                self.home_url(out, "cal:schedule-inbox-URL", "inbox/")
            }
            (Known::ScheduleOutboxUrl, Kind::Principal(..)) => {
                self.home_url(out, "cal:schedule-outbox-URL", "outbox/")
            }
            (Known::ScheduleDefaultCalendarUrl, Kind::Principal(..)) => {
                self.home_url(out, "cal:schedule-default-calendar-URL", "personal/")
            }
            (Known::CurrentUserPrincipal | Known::PrincipalUrl, _) => {
                let tag = if prop == Known::PrincipalUrl {
                    "d:principal-URL"
                } else {
                    "d:current-user-principal"
                };
                out.push('<');
                out.push_str(tag);
                out.push_str("><d:href>");
                escape_into(out, self.principal_href);
                out.push_str("</d:href></");
                out.push_str(tag);
                out.push('>');
            }
            _ => {
                return prop
                    .identity()
                    .is_some_and(|(namespace, name)| self.write_declared(namespace, name, out));
            }
        }
        true
    }
}

pub(crate) struct TrashRow<'a> {
    pub file: FileRow<'a>,
    pub location: Option<&'a str>,
}

impl Resource for TrashRow<'_> {
    fn write_href(&self, out: &mut String) {
        self.file.write_href(out);
    }

    fn write_prop(&self, prop: Known, ctx: &Ctx<'_>, out: &mut String) -> bool {
        let node = &self.file.entry.node;
        match prop {
            Known::TrashFilename | Known::DisplayName => {
                let tag = if prop == Known::DisplayName {
                    "d:displayname"
                } else {
                    "nc:trashbin-filename"
                };
                text_element(out, tag, &node.name);
            }
            Known::TrashLocation => match self.location {
                Some(location) => text_element(out, "nc:trashbin-original-location", location),
                None => return false,
            },
            Known::TrashDeletion => {
                int_element(
                    out,
                    "nc:trashbin-deletion-time",
                    node.trashed_at.unwrap_or(0),
                );
            }
            Known::Permissions => text_element(out, "oc:permissions", TRASH_PERMISSIONS),
            Known::QuotaUsed | Known::QuotaAvailable | Known::Favorite => return false,
            _ => return self.file.write_prop(prop, ctx, out),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render<R: Resource>(row: &R, prop: Known) -> Option<String> {
        let mut out = String::new();
        let ctx = Ctx::new("oc", None);
        row.write_prop(prop, &ctx, &mut out).then_some(out)
    }

    #[test]
    fn chunk_rows_are_files_and_the_folder_is_a_collection() {
        let chunk = ChunkRow {
            prefix: "/u/",
            name: "00001",
            size: Some(5),
        };
        assert_eq!(
            render(&chunk, Known::ContentLength).unwrap(),
            "<d:getcontentlength>5</d:getcontentlength>"
        );
        let folder = ChunkRow {
            prefix: "/u/",
            name: "id",
            size: None,
        };
        assert!(render(&folder, Known::ContentLength).is_none());
        let mut href = String::new();
        folder.write_href(&mut href);
        assert_eq!(href, "/u/id/");
    }

    #[test]
    fn principal_row_points_at_itself() {
        let row = VirtualRow {
            href: "/p/",
            name: "alice",
            kind: Kind::Principal("Alice", &[]),
            principal_href: "/p/",
            email: None,
        };
        assert!(
            render(&row, Known::ResourceType)
                .unwrap()
                .contains("<d:principal/>")
        );
        assert_eq!(
            render(&row, Known::CurrentUserPrincipal).unwrap(),
            "<d:current-user-principal><d:href>/p/</d:href></d:current-user-principal>"
        );
    }
}
