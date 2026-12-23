use acloud_core::collections::{Collection, Grantee, Head, Kind, Object, Role, ShareEntry};

use crate::date::http_date;
use crate::path::encode_segment;
use crate::props::Known;
use crate::render::{Ctx, Resource};
use crate::xml::write::{escape_into, int_element, raw_element, text_element};

const SYNC_PREFIX: &str = "http://sabre.io/ns/sync/";
const CALENDAR_REPORTS: [&str; 3] = [
    "cal:calendar-query",
    "cal:calendar-multiget",
    "d:sync-collection",
];
const BOOK_REPORTS: [&str; 3] = [
    "card:addressbook-query",
    "card:addressbook-multiget",
    "d:sync-collection",
];
const PRIVILEGES: [&str; 6] = [
    "read",
    "write",
    "write-properties",
    "write-content",
    "bind",
    "unbind",
];

pub(crate) fn sync_token(seq: i64) -> String {
    format!("{SYNC_PREFIX}{seq}")
}

pub(crate) fn parse_sync_token(token: &str) -> Option<i64> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return Some(0);
    }
    trimmed.strip_prefix(SYNC_PREFIX)?.parse().ok()
}

fn push_escaped_cr(out: &mut String, text: &str) {
    let mut escaped = String::with_capacity(text.len() + 16);
    escape_into(&mut escaped, text);
    out.push_str(&escaped.replace('\r', "&#13;"));
}

pub(crate) struct Shared<'a> {
    pub home: &'a str,
    pub role: Role,
    pub owner_principal: &'a str,
    pub owner_display: &'a str,
}

pub(crate) struct CollectionRow<'a> {
    pub collection: &'a Collection,
    pub kind: Kind,
    pub base: &'a str,
    pub principal_href: &'a str,
    pub shared: Option<&'a Shared<'a>>,
    pub invited: &'a [ShareEntry],
}

impl CollectionRow<'_> {
    fn reports(&self, out: &mut String) {
        let list = match self.kind {
            Kind::Calendar => CALENDAR_REPORTS,
            Kind::AddressBook => BOOK_REPORTS,
        };
        out.push_str("<d:supported-report-set>");
        for report in list {
            out.push_str("<d:supported-report><d:report><");
            out.push_str(report);
            out.push_str("/></d:report></d:supported-report>");
        }
        out.push_str("</d:supported-report-set>");
    }

    fn privileges(&self, out: &mut String) {
        let writable = self.shared.is_none_or(|shared| shared.role.can_write());
        out.push_str("<d:current-user-privilege-set>");
        for privilege in PRIVILEGES
            .iter()
            .take(if writable { PRIVILEGES.len() } else { 1 })
        {
            out.push_str("<d:privilege><d:");
            out.push_str(privilege);
            out.push_str("/></d:privilege>");
        }
        out.push_str("</d:current-user-privilege-set>");
    }

    fn invite(&self, out: &mut String) {
        out.push_str("<oc:invite>");
        for entry in self.invited {
            let (href, name) = match &entry.grantee {
                Grantee::User {
                    username,
                    display_name,
                    ..
                } => (
                    acloud_core::calendar::address_of(username),
                    display_name.clone(),
                ),
                Grantee::Group { name, .. } => {
                    (format!("principal:principals/groups/{name}"), name.clone())
                }
            };
            out.push_str("<oc:user><d:href>");
            escape_into(out, &href);
            out.push_str("</d:href><oc:common-name>");
            escape_into(out, &name);
            out.push_str("</oc:common-name><oc:invite-accepted/><oc:access>");
            out.push_str(if entry.role.can_write() {
                "<oc:read-write/>"
            } else {
                "<oc:read/>"
            });
            out.push_str("</oc:access></oc:user>");
        }
        out.push_str("</oc:invite>");
    }

    fn components(&self, out: &mut String) {
        out.push_str("<cal:supported-calendar-component-set>");
        for name in &self.collection.components {
            out.push_str("<cal:comp name=\"");
            escape_into(out, name);
            out.push_str("\"/>");
        }
        out.push_str("</cal:supported-calendar-component-set>");
    }

    fn optional_text(tag: &str, text: &str, out: &mut String) -> bool {
        if text.is_empty() {
            return false;
        }
        text_element(out, tag, text);
        true
    }

    fn calendar_only(&self, prop: Known, out: &mut String) -> bool {
        if self.kind != Kind::Calendar {
            return false;
        }
        match prop {
            Known::SupportedComponents => self.components(out),
            Known::CalendarDescription => {
                return Self::optional_text(
                    "cal:calendar-description",
                    &self.collection.description,
                    out,
                );
            }
            Known::CalendarColor => {
                return Self::optional_text("ic:calendar-color", &self.collection.color, out);
            }
            Known::CalendarTimezone => {
                return Self::optional_text(
                    "cal:calendar-timezone",
                    &self.collection.timezone,
                    out,
                );
            }
            Known::MaxResourceSize => {
                int_element(
                    out,
                    "cal:max-resource-size",
                    i64::try_from(acloud_core::collections::MAX_OBJECT_BYTES).unwrap_or(0),
                );
            }
            _ => return false,
        }
        true
    }
}

impl Resource for CollectionRow<'_> {
    fn write_href(&self, out: &mut String) {
        out.push_str(self.base);
        encode_segment(
            out,
            self.shared
                .map_or(self.collection.uri.as_str(), |shared| shared.home),
        );
        out.push('/');
    }

    fn write_prop(&self, prop: Known, _: &Ctx<'_>, out: &mut String) -> bool {
        match prop {
            Known::ResourceType if self.kind == Kind::Calendar => {
                raw_element(out, "d:resourcetype", "<d:collection/><cal:calendar/>");
            }
            Known::ResourceType => raw_element(out, "d:resourcetype", "<d:collection/><card:addressbook/>"),
            Known::DisplayName => match self.shared {
                Some(shared) => text_element(out, "d:displayname", &format!("{} ({})", self.collection.display_name, shared.owner_display)),
                None => text_element(out, "d:displayname", &self.collection.display_name),
            },
            Known::GetCtag => text_element(out, "cs:getctag", &sync_token(self.collection.sync_seq)),
            Known::SyncToken => text_element(out, "d:sync-token", &sync_token(self.collection.sync_seq)),
            Known::SupportedReportSet => self.reports(out),
            Known::CurrentUserPrivilegeSet => self.privileges(out),
            Known::Owner => {
                out.push_str("<d:owner><d:href>");
                escape_into(out, self.shared.map_or(self.principal_href, |shared| shared.owner_principal));
                out.push_str("</d:href></d:owner>");
            }
            Known::OwnerPrincipal if self.shared.is_some() => {
                let owner = self.shared.map_or(self.principal_href, |shared| shared.owner_principal);
                out.push_str("<oc:owner-principal>");
                escape_into(out, owner);
                out.push_str("</oc:owner-principal>");
            }
            Known::ReadOnly if self.shared.is_some() => {
                let writable = self.shared.is_some_and(|shared| shared.role.can_write());
                out.push_str(if writable { "<oc:read-only>0</oc:read-only>" } else { "<oc:read-only>1</oc:read-only>" });
            }
            Known::Invite if self.shared.is_none() => self.invite(out),
            Known::AllowedSharingModes if self.shared.is_none() => out.push_str("<cs:allowed-sharing-modes><cs:can-be-shared/></cs:allowed-sharing-modes>"),
            Known::AddressbookDescription if self.kind == Kind::AddressBook => {
                return Self::optional_text("card:addressbook-description", &self.collection.description, out);
            }
            Known::SupportedAddressData if self.kind == Kind::AddressBook => out.push_str(
                "<card:supported-address-data><card:address-data-type content-type=\"text/vcard\" version=\"3.0\"/><card:address-data-type content-type=\"text/vcard\" version=\"4.0\"/></card:supported-address-data>",
            ),
            other => return self.calendar_only(other, out),
        }
        true
    }
}

pub(crate) struct ObjectRow<'a> {
    pub uri: &'a str,
    pub etag: &'a str,
    pub size: i32,
    pub component: &'a str,
    pub modified_at: i64,
    pub data: Option<&'a str>,
    pub prefix: &'a str,
    pub kind: Kind,
}

impl<'a> ObjectRow<'a> {
    pub(crate) fn from_head(head: &'a Head, prefix: &'a str, kind: Kind) -> Self {
        Self {
            uri: &head.uri,
            etag: &head.etag,
            size: head.size,
            component: &head.component,
            modified_at: head.modified_at,
            data: None,
            prefix,
            kind,
        }
    }

    pub(crate) fn from_object(object: &'a Object, prefix: &'a str, kind: Kind) -> Self {
        Self {
            uri: &object.uri,
            etag: &object.etag,
            size: object.size,
            component: &object.component,
            modified_at: object.modified_at,
            data: Some(&object.data),
            prefix,
            kind,
        }
    }

    fn content_type(&self) -> String {
        match self.kind {
            Kind::Calendar => format!(
                "text/calendar; charset=utf-8; component={}",
                self.component.to_lowercase()
            ),
            Kind::AddressBook => "text/vcard; charset=utf-8".to_owned(),
        }
    }
}

impl Resource for ObjectRow<'_> {
    fn write_href(&self, out: &mut String) {
        out.push_str(self.prefix);
        encode_segment(out, self.uri);
    }

    fn write_prop(&self, prop: Known, _: &Ctx<'_>, out: &mut String) -> bool {
        match (prop, self.data) {
            (Known::ResourceType, _) => out.push_str("<d:resourcetype/>"),
            (Known::ETag, _) => {
                out.push_str("<d:getetag>\"");
                escape_into(out, self.etag);
                out.push_str("\"</d:getetag>");
            }
            (Known::ContentLength, _) => {
                int_element(out, "d:getcontentlength", i64::from(self.size))
            }
            (Known::ContentType, _) => text_element(out, "d:getcontenttype", &self.content_type()),
            (Known::LastModified, _) => {
                text_element(out, "d:getlastmodified", &http_date(self.modified_at))
            }
            (Known::CalendarData, Some(data)) if self.kind == Kind::Calendar => {
                out.push_str("<cal:calendar-data>");
                push_escaped_cr(out, data);
                out.push_str("</cal:calendar-data>");
            }
            (Known::AddressData, Some(data)) if self.kind == Kind::AddressBook => {
                out.push_str("<card:address-data>");
                push_escaped_cr(out, data);
                out.push_str("</card:address-data>");
            }
            _ => return false,
        }
        true
    }
}
