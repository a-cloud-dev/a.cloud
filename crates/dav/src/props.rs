pub(crate) use crate::known::Known;
use crate::known::TABLE;
use crate::xml::write::escape_into;

pub(crate) const NS_DAV: &str = "DAV:";
pub(crate) const NS_OC: &str = "http://owncloud.org/ns";
pub(crate) const NS_NC: &str = "http://nextcloud.org/ns";
pub(crate) const NS_OCS: &str = "http://open-collaboration-services.org/ns";
pub(crate) const NS_CARD: &str = "urn:ietf:params:xml:ns:carddav";
pub(crate) const NS_CS: &str = "http://calendarserver.org/ns/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Prop {
    Known(Known),
    Unknown { ns: String, name: String },
}

const FILE_DEFAULTS: &[Known] = &[
    Known::ResourceType,
    Known::LastModified,
    Known::ContentLength,
    Known::ContentType,
    Known::ETag,
    Known::DisplayName,
    Known::QuotaUsed,
    Known::QuotaAvailable,
    Known::Id,
    Known::FileId,
    Known::Permissions,
    Known::Size,
    Known::OwnerId,
    Known::OwnerDisplayName,
];

const VIRTUAL_DEFAULTS: &[Known] = &[
    Known::ResourceType,
    Known::DisplayName,
    Known::CurrentUserPrincipal,
];

impl Prop {
    pub(crate) fn from_name(ns: &str, local: &str) -> Self {
        TABLE
            .iter()
            .find(|entry| entry.ns == ns && entry.local == local)
            .map_or_else(
                || Self::Unknown {
                    ns: ns.to_owned(),
                    name: local.to_owned(),
                },
                |entry| Self::Known(entry.known),
            )
    }

    pub(crate) fn is(&self, known: Known) -> bool {
        matches!(self, Self::Known(found) if *found == known)
    }
}

pub(crate) struct Column {
    pub known: Option<Known>,
    pub unknown: Option<(String, String)>,
    pub empty: String,
}

impl Column {
    pub(crate) fn new(prop: &Prop) -> Self {
        match prop {
            Prop::Known(known) => {
                let tag = TABLE
                    .iter()
                    .find(|entry| entry.known == *known)
                    .map_or("d:unknown", |entry| entry.tag);
                Self {
                    known: Some(*known),
                    unknown: None,
                    empty: format!("<{tag}/>"),
                }
            }
            Prop::Unknown { ns, name } => {
                let mut empty = format!("<{name} xmlns=\"");
                escape_into(&mut empty, ns);
                empty.push_str("\"/>");
                Self {
                    known: None,
                    unknown: Some((ns.clone(), name.clone())),
                    empty,
                }
            }
        }
    }
}

pub(crate) fn is_reserved_namespace(ns: &str) -> bool {
    matches!(ns, NS_DAV | NS_OC | NS_NC | NS_OCS | NS_CARD | NS_CS)
}

pub(crate) fn columns(props: &[Prop]) -> Vec<Column> {
    props.iter().map(Column::new).collect()
}

fn from_known(list: &[Known]) -> Vec<Prop> {
    list.iter().copied().map(Prop::Known).collect()
}

pub(crate) fn file_defaults() -> Vec<Prop> {
    from_known(FILE_DEFAULTS)
}

pub(crate) fn virtual_defaults() -> Vec<Prop> {
    from_known(VIRTUAL_DEFAULTS)
}

pub(crate) fn all_known() -> Vec<Prop> {
    TABLE.iter().map(|entry| Prop::Known(entry.known)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_names_resolve_by_namespace() {
        assert_eq!(Prop::from_name(NS_DAV, "getetag"), Prop::Known(Known::ETag));
        assert_eq!(Prop::from_name(NS_OC, "fileid"), Prop::Known(Known::FileId));
        assert!(matches!(
            Prop::from_name(NS_NC, "getetag"),
            Prop::Unknown { .. }
        ));
    }

    #[test]
    fn unknown_column_declares_its_namespace() {
        let column = Column::new(&Prop::from_name("urn:x&y", "thing"));
        assert_eq!(column.empty, "<thing xmlns=\"urn:x&amp;y\"/>");
        assert!(column.known.is_none());
    }

    #[test]
    fn every_known_prop_has_a_table_row() {
        for prop in all_known() {
            assert!(Column::new(&prop).known.is_some());
        }
    }
}
