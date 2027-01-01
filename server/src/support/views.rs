use std::collections::HashMap;

use acloud_api as api;
use acloud_core::tokens::AppToken;
use acloud_core::users::User;
use acloud_core::users::deletion::Fate;
use acloud_files::shares::{Share, SharedWith};
use acloud_files::teams::TeamFolder;
use acloud_files::{Entry, Permissions, Person, Usage};
use acloud_people::groups::Group;
use acloud_people::leaving::Progress;
use acloud_render::can_thumbnail;

pub fn person(user: &User) -> api::Person {
    api::Person {
        id: user.id,
        username: user.username.clone(),
        display_name: user.display_name.clone(),
    }
}

pub fn share_person(user: &User, shows_position: bool) -> api::SharePerson {
    let shown = |text: &String| {
        if shows_position {
            text.clone()
        } else {
            String::new()
        }
    };
    api::SharePerson {
        id: user.id,
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        title: shown(&user.title),
        department: shown(&user.department),
    }
}

pub const fn usage(usage: Usage) -> api::Usage {
    api::Usage {
        used: usage.used,
        trashed: usage.trashed,
        quota: usage.quota,
    }
}

pub fn me(user: &User, used: Usage, avatar_version: Option<i64>, shows_position: bool) -> api::Me {
    api::Me {
        id: user.id,
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        email: user.email.clone(),
        email_confirmed: user.email_confirmed,
        is_admin: user.is_admin,
        title: user.title.clone(),
        shows_position,
        usage: usage(used),
        start_page: user.start_page.clone(),
        time_zone: user.time_zone.clone(),
        avatar_version,
    }
}

pub fn source(from: Option<i64>, sources: &HashMap<i64, String>) -> Option<String> {
    from.map(|provider| sources.get(&provider).cloned().unwrap_or_default())
}

pub fn admin_user(user: &User, used: Usage, sources: &HashMap<i64, String>) -> api::AdminUser {
    api::AdminUser {
        id: user.id,
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        email: user.email.clone(),
        email_confirmed: user.email_confirmed,
        is_admin: user.is_admin,
        is_disabled: user.is_disabled,
        title: user.title.clone(),
        department: user.department.clone(),
        title_from: source(user.title_from, sources),
        department_from: source(user.department_from, sources),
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
        owner: known(&entry.owner),
        modified_by: entry.modified_by.as_ref().map(known),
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

pub fn known(person: &Person) -> api::Person {
    api::Person {
        id: person.id,
        username: person.username.clone(),
        display_name: person.name.clone(),
    }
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
        api::Role::Viewer => Permissions::READ,
    }
}

pub fn share(share: &Share, app_url: &str) -> api::ShareView {
    let grantee = match &share.with {
        SharedWith::Person { person, .. } => api::ShareGrantee::User {
            person: known(person),
        },
        SharedWith::Group { id, name, .. } => api::ShareGrantee::Group {
            id: *id,
            name: name.clone(),
        },
        SharedWith::Link {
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

pub const fn team_role(permissions: Permissions) -> api::TeamRole {
    match permissions {
        Permissions::READ => api::TeamRole::Viewer,
        Permissions::EDITOR => api::TeamRole::Editor,
        Permissions::ALL => api::TeamRole::Manager,
        _ => api::TeamRole::Custom,
    }
}

pub fn leaving(progress: &Progress) -> api::LeavingView {
    api::LeavingView {
        done: progress.done,
        all: progress.all,
        is_stuck: progress.is_stuck(),
        has_a_way_out: progress.has_a_way_out(),
        next_at: progress.due_at,
        receiver: receiver(progress),
    }
}

fn receiver(progress: &Progress) -> Option<api::LeavingReceiverView> {
    let (mode, id) = match progress.fate() {
        Fate::Keep => return None,
        Fate::ToUser(id) => (api::DeletionMode::User, id),
        Fate::ToTeamFolder(id) => (api::DeletionMode::Team, id),
    };
    Some(api::LeavingReceiverView {
        mode,
        id,
        name: progress.receiver_name.clone(),
        is_gone: progress.is_receiver_gone,
    })
}

pub fn team_folder(folder: &TeamFolder) -> api::TeamFolderView {
    api::TeamFolderView {
        id: folder.id,
        name: folder.name.clone(),
        node_id: folder.node_id,
        quota_bytes: folder.usage.quota,
        used: folder.usage.used,
        trashed: folder.usage.trashed,
        deleted_at: folder.deleted_at,
        leaving: None,
        groups: folder
            .groups
            .iter()
            .map(|group| api::TeamGroupView {
                group_id: group.group_id,
                name: group.name.clone(),
                role: team_role(group.permissions),
                permissions: group.permissions.bits(),
            })
            .collect(),
    }
}
