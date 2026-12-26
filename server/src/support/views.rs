use acloud_api as api;
use acloud_core::files::{Entry, Permissions, Usage};
use acloud_core::groups::Group;
use acloud_core::shares::{Grantee, Share};
use acloud_core::teams::{Role, TeamFolder};
use acloud_core::tokens::AppToken;
use acloud_core::users::User;

use crate::support::thumbnails::can_thumbnail;

pub fn person(user: &User) -> api::Person {
    api::Person {
        id: user.id,
        username: user.username.clone(),
        display_name: user.display_name.clone(),
    }
}

pub const fn usage(usage: Usage) -> api::Usage {
    api::Usage {
        used: usage.used,
        trashed: usage.trashed,
        quota: usage.quota,
    }
}

pub fn me(user: &User, used: Usage, time_zone: String, avatar_version: Option<i64>) -> api::Me {
    api::Me {
        id: user.id,
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        email: user.email.clone(),
        email_confirmed: user.email_confirmed,
        is_admin: user.is_admin,
        usage: usage(used),
        start_page: user.start_page.clone(),
        time_zone,
        avatar_version,
    }
}

pub fn admin_user(user: &User, used: Usage) -> api::AdminUser {
    api::AdminUser {
        id: user.id,
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        email: user.email.clone(),
        email_confirmed: user.email_confirmed,
        is_admin: user.is_admin,
        is_disabled: user.is_disabled,
        usage: usage(used),
        created_at: user.created_at,
    }
}

pub fn file_entry(entry: &Entry) -> api::FileEntry {
    let node = &entry.node;
    api::FileEntry {
        id: node.id,
        name: entry.name.clone(),
        is_dir: node.is_dir,
        size: node.size,
        mime: node.mime.clone(),
        etag: node.etag.clone(),
        modified_at: node.mtime,
        created_at: node.created_at,
        trashed_at: node.trashed_at,
        owner: api::Person {
            id: node.owner_id,
            username: entry.owner_username.clone(),
            display_name: entry.owner_name.clone(),
        },
        modified_by: modified_by(entry),
        can_edit: entry.permissions.allows(Permissions::UPDATE),
        can_delete: entry.permissions.allows(Permissions::DELETE),
        can_share: entry.permissions.allows(Permissions::SHARE),
        is_mount: entry.is_mount,
        is_starred: entry.is_starred,
        is_shared: entry.is_shared,
        has_thumbnail: node.content().is_ok()
            && (entry.has_preview || can_thumbnail(&node.mime, node.size)),
        place: None,
    }
}

pub fn modified_by(entry: &Entry) -> Option<api::Person> {
    let (id, username, display_name) = (
        entry.node.modified_by?,
        entry.modified_by_username.as_ref()?,
        entry.modified_by_name.as_ref()?,
    );

    Some(api::Person {
        id,
        username: username.clone(),
        display_name: display_name.clone(),
    })
}

pub fn file_entries(entries: &[Entry]) -> Vec<api::FileEntry> {
    entries.iter().map(file_entry).collect()
}

pub fn group(group: &Group) -> api::GroupView {
    api::GroupView {
        id: group.id,
        name: group.name.clone(),
        member_count: group.member_count,
    }
}

pub fn token(token: &AppToken, app: Option<api::AppPasswordTarget>) -> api::AppTokenView {
    api::AppTokenView {
        id: token.id,
        name: token.name.clone(),
        created_at: token.created_at,
        last_used_at: token.last_used_at,
        last_ip: token.last_ip.clone(),
        app,
    }
}

pub fn role(permissions: Permissions) -> api::Role {
    if permissions.allows(Permissions::UPDATE) {
        api::Role::Editor
    } else {
        api::Role::Viewer
    }
}

pub fn permissions(role: &api::Role) -> Permissions {
    match role {
        api::Role::Editor => Permissions::EDITOR,
        api::Role::Viewer => Permissions::VIEWER,
    }
}

pub fn share(share: &Share, app_url: &str) -> api::ShareView {
    let grantee = match &share.grantee {
        Grantee::User(user) => api::ShareGrantee::User {
            person: person(user),
        },
        Grantee::Group(group) => api::ShareGrantee::Group {
            id: group.id,
            name: group.name.clone(),
        },
        Grantee::Link {
            token,
            has_password,
        } => api::ShareGrantee::Link {
            url: format!("{app_url}/s/{token}"),
            has_password: *has_password,
        },
    };
    api::ShareView {
        id: share.id,
        node_id: share.node_id,
        grantee,
        role: role(share.permissions),
        expires_at: share.expires_at,
    }
}

pub const fn team_role(role: Role) -> api::TeamRole {
    match role {
        Role::Viewer => api::TeamRole::Viewer,
        Role::Editor => api::TeamRole::Editor,
        Role::Manager => api::TeamRole::Manager,
        Role::Custom => api::TeamRole::Custom,
    }
}

pub fn team_folder(folder: &TeamFolder) -> api::TeamFolderView {
    api::TeamFolderView {
        id: folder.id,
        name: folder.name.clone(),
        node_id: folder.node_id,
        quota_bytes: folder.quota_bytes,
        used: folder.used,
        trashed: folder.trashed,
        deleted_at: folder.deleted_at,
        groups: folder
            .groups
            .iter()
            .map(|group| api::TeamGroupView {
                group_id: group.group_id,
                name: group.name.clone(),
                role: team_role(Role::of(group.permissions)),
                permissions: group.permissions,
            })
            .collect(),
    }
}
