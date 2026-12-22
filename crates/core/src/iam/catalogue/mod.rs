mod actions;
mod roles;

use super::model::Ladder;

pub use actions::ACTIONS;
pub use roles::ROLES;

#[derive(Debug)]
pub struct ActionDef {
    pub id: &'static str,
    pub ladder: Ladder,
    pub area: &'static str,
    pub summary: &'static str,
    pub grantable: bool,
    pub bit: i32,
}

#[derive(Debug)]
pub struct RoleDef {
    pub ladder: Ladder,
    pub name: &'static str,
    pub level: i32,
    pub summary: &'static str,
    pub actions: &'static [&'static str],
}

pub const SHARE_LINK: &str = "files.share.link";
pub const SHARE_FEDERATED: &str = "files.share.federated";
pub const OFFICE_VIEW: &str = "office.doc.view";
pub const OFFICE_COMMENT: &str = "office.doc.comment";
pub const OFFICE_EDIT: &str = "office.doc.edit";
pub const MANAGE: &str = "iam.manage";
pub const NODE_READ: &str = "files.node.read";
pub const NODE_UPDATE: &str = "files.node.update";
pub const NODE_CREATE: &str = "files.node.create";
pub const NODE_DELETE: &str = "files.node.delete";
pub const NODE_SHARE: &str = "files.node.share";
pub const ITEMS_READ: &str = "collections.items.read";
pub const ITEMS_WRITE: &str = "collections.items.write";
pub const SHARING_MANAGE: &str = "collections.sharing.manage";

pub fn action(id: &str) -> Option<&'static ActionDef> {
    ACTIONS.iter().find(|action| action.id == id)
}

pub fn role(ladder: Ladder, name: &str) -> Option<&'static RoleDef> {
    ROLES
        .iter()
        .find(|role| role.ladder == ladder && role.name == name)
}

pub fn role_at(ladder: Ladder, level: i32) -> Option<&'static RoleDef> {
    ROLES
        .iter()
        .find(|role| role.ladder == ladder && role.level == level)
}

pub fn roles_of(ladder: Ladder) -> impl Iterator<Item = &'static RoleDef> {
    ROLES.iter().filter(move |role| role.ladder == ladder)
}
