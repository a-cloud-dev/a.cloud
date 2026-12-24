use crate::props::{NS_CARD, NS_CS, NS_DAV, NS_NC, NS_OC, NS_OCS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Known {
    ResourceType,
    ContentLength,
    ContentType,
    ETag,
    LastModified,
    CreationDate,
    DisplayName,
    QuotaUsed,
    QuotaAvailable,
    Id,
    FileId,
    Permissions,
    Size,
    Favorite,
    OwnerId,
    OwnerDisplayName,
    ShareTypes,
    Checksums,
    SharePermissions,
    HasPreview,
    MountType,
    GroupFolderId,
    IsEncrypted,
    CreationTime,
    UploadTime,
    FolderCount,
    FileCount,
    TrashFilename,
    TrashLocation,
    TrashDeletion,
    CurrentUserPrincipal,
    PrincipalUrl,
    SupportedLock,
    LockDiscovery,
    AddressbookHomeSet,
    AddressData,
    AddressbookDescription,
    GetCtag,
    SyncToken,
    SupportedReportSet,
    SupportedAddressData,
    Owner,
    CurrentUserPrivilegeSet,
    OwnerPrincipal,
    ReadOnly,
    Invite,
    AllowedSharingModes,
}

impl Known {
    pub(crate) fn identity(self) -> Option<(&'static str, &'static str)> {
        TABLE
            .iter()
            .find(|entry| entry.known == self)
            .map(|entry| (entry.ns, entry.local))
    }
}

pub(crate) struct Entry {
    pub(crate) known: Known,
    pub(crate) ns: &'static str,
    pub(crate) local: &'static str,
    pub(crate) tag: &'static str,
}

const fn entry(known: Known, ns: &'static str, local: &'static str, tag: &'static str) -> Entry {
    Entry {
        known,
        ns,
        local,
        tag,
    }
}

pub(crate) const TABLE: &[Entry] = &[
    entry(
        Known::ResourceType,
        NS_DAV,
        "resourcetype",
        "d:resourcetype",
    ),
    entry(
        Known::ContentLength,
        NS_DAV,
        "getcontentlength",
        "d:getcontentlength",
    ),
    entry(
        Known::ContentType,
        NS_DAV,
        "getcontenttype",
        "d:getcontenttype",
    ),
    entry(Known::ETag, NS_DAV, "getetag", "d:getetag"),
    entry(
        Known::LastModified,
        NS_DAV,
        "getlastmodified",
        "d:getlastmodified",
    ),
    entry(
        Known::CreationDate,
        NS_DAV,
        "creationdate",
        "d:creationdate",
    ),
    entry(Known::DisplayName, NS_DAV, "displayname", "d:displayname"),
    entry(
        Known::QuotaUsed,
        NS_DAV,
        "quota-used-bytes",
        "d:quota-used-bytes",
    ),
    entry(
        Known::QuotaAvailable,
        NS_DAV,
        "quota-available-bytes",
        "d:quota-available-bytes",
    ),
    entry(
        Known::CurrentUserPrincipal,
        NS_DAV,
        "current-user-principal",
        "d:current-user-principal",
    ),
    entry(
        Known::PrincipalUrl,
        NS_DAV,
        "principal-URL",
        "d:principal-URL",
    ),
    entry(
        Known::SupportedLock,
        NS_DAV,
        "supportedlock",
        "d:supportedlock",
    ),
    entry(
        Known::LockDiscovery,
        NS_DAV,
        "lockdiscovery",
        "d:lockdiscovery",
    ),
    entry(
        Known::AddressbookHomeSet,
        NS_CARD,
        "addressbook-home-set",
        "card:addressbook-home-set",
    ),
    entry(
        Known::AddressData,
        NS_CARD,
        "address-data",
        "card:address-data",
    ),
    entry(
        Known::AddressbookDescription,
        NS_CARD,
        "addressbook-description",
        "card:addressbook-description",
    ),
    entry(Known::GetCtag, NS_CS, "getctag", "cs:getctag"),
    entry(Known::SyncToken, NS_DAV, "sync-token", "d:sync-token"),
    entry(
        Known::SupportedReportSet,
        NS_DAV,
        "supported-report-set",
        "d:supported-report-set",
    ),
    entry(
        Known::SupportedAddressData,
        NS_CARD,
        "supported-address-data",
        "card:supported-address-data",
    ),
    entry(Known::Owner, NS_DAV, "owner", "d:owner"),
    entry(
        Known::CurrentUserPrivilegeSet,
        NS_DAV,
        "current-user-privilege-set",
        "d:current-user-privilege-set",
    ),
    entry(Known::Id, NS_OC, "id", "oc:id"),
    entry(Known::FileId, NS_OC, "fileid", "oc:fileid"),
    entry(Known::Permissions, NS_OC, "permissions", "oc:permissions"),
    entry(Known::Size, NS_OC, "size", "oc:size"),
    entry(Known::Favorite, NS_OC, "favorite", "oc:favorite"),
    entry(Known::OwnerId, NS_OC, "owner-id", "oc:owner-id"),
    entry(
        Known::OwnerDisplayName,
        NS_OC,
        "owner-display-name",
        "oc:owner-display-name",
    ),
    entry(Known::ShareTypes, NS_OC, "share-types", "oc:share-types"),
    entry(Known::Checksums, NS_OC, "checksums", "oc:checksums"),
    entry(
        Known::SharePermissions,
        NS_OCS,
        "share-permissions",
        "ocs:share-permissions",
    ),
    entry(Known::HasPreview, NS_NC, "has-preview", "nc:has-preview"),
    entry(Known::MountType, NS_NC, "mount-type", "nc:mount-type"),
    entry(
        Known::GroupFolderId,
        NS_NC,
        "group-folder-id",
        "nc:group-folder-id",
    ),
    entry(Known::IsEncrypted, NS_NC, "is-encrypted", "nc:is-encrypted"),
    entry(
        Known::CreationTime,
        NS_NC,
        "creation_time",
        "nc:creation_time",
    ),
    entry(Known::UploadTime, NS_NC, "upload_time", "nc:upload_time"),
    entry(
        Known::FolderCount,
        NS_NC,
        "contained-folder-count",
        "nc:contained-folder-count",
    ),
    entry(
        Known::FileCount,
        NS_NC,
        "contained-file-count",
        "nc:contained-file-count",
    ),
    entry(
        Known::TrashFilename,
        NS_NC,
        "trashbin-filename",
        "nc:trashbin-filename",
    ),
    entry(
        Known::TrashLocation,
        NS_NC,
        "trashbin-original-location",
        "nc:trashbin-original-location",
    ),
    entry(
        Known::TrashDeletion,
        NS_NC,
        "trashbin-deletion-time",
        "nc:trashbin-deletion-time",
    ),
    entry(
        Known::OwnerPrincipal,
        NS_OC,
        "owner-principal",
        "oc:owner-principal",
    ),
    entry(Known::ReadOnly, NS_OC, "read-only", "oc:read-only"),
    entry(Known::Invite, NS_OC, "invite", "oc:invite"),
    entry(
        Known::AllowedSharingModes,
        NS_CS,
        "allowed-sharing-modes",
        "cs:allowed-sharing-modes",
    ),
];
