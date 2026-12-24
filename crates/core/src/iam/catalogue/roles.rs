use super::{
    ITEMS_READ, ITEMS_WRITE, MANAGE, NODE_CREATE, NODE_DELETE, NODE_READ, NODE_SHARE, NODE_UPDATE,
    RoleDef, SHARE_FEDERATED, SHARE_LINK, SHARING_MANAGE,
};
use crate::iam::model::Ladder;

pub static ROLES: &[RoleDef] = &[
    RoleDef {
        ladder: Ladder::Site,
        name: "user",
        level: 1,
        summary: "A signed-in account",
        actions: &[SHARE_LINK, SHARE_FEDERATED],
    },
    RoleDef {
        ladder: Ladder::Site,
        name: "admin",
        level: 2,
        summary: "An administrator of the whole cloud",
        actions: &[SHARE_LINK, SHARE_FEDERATED, MANAGE],
    },
    RoleDef {
        ladder: Ladder::Mail,
        name: "reader",
        level: 1,
        summary: "Read a mailbox",
        actions: &["mail.mailbox.read"],
    },
    RoleDef {
        ladder: Ladder::Mail,
        name: "sender",
        level: 2,
        summary: "Also send mail",
        actions: &["mail.mailbox.read", "mail.mailbox.send"],
    },
    RoleDef {
        ladder: Ladder::Mail,
        name: "owner",
        level: 3,
        summary: "Also change the mailbox",
        actions: &[
            "mail.mailbox.read",
            "mail.mailbox.send",
            "mail.mailbox.manage",
        ],
    },
    RoleDef {
        ladder: Ladder::Collections,
        name: "view",
        level: 1,
        summary: "Reads everything",
        actions: &[ITEMS_READ],
    },
    RoleDef {
        ladder: Ladder::Collections,
        name: "edit",
        level: 2,
        summary: "Reads and changes items",
        actions: &[ITEMS_READ, ITEMS_WRITE],
    },
    RoleDef {
        ladder: Ladder::Collections,
        name: "manage",
        level: 3,
        summary: "Also shares and configures",
        actions: &[ITEMS_READ, ITEMS_WRITE, SHARING_MANAGE],
    },
    RoleDef {
        ladder: Ladder::Collections,
        name: "owner",
        level: 4,
        summary: "The owner",
        actions: &[ITEMS_READ, ITEMS_WRITE, SHARING_MANAGE],
    },
    RoleDef {
        ladder: Ladder::Files,
        name: "viewer",
        level: 1,
        summary: "Read only",
        actions: &[NODE_READ],
    },
    RoleDef {
        ladder: Ladder::Files,
        name: "editor",
        level: 2,
        summary: "Read, change, create and delete",
        actions: &[NODE_READ, NODE_UPDATE, NODE_CREATE, NODE_DELETE],
    },
    RoleDef {
        ladder: Ladder::Files,
        name: "full",
        level: 3,
        summary: "Everything including sharing",
        actions: &[NODE_READ, NODE_UPDATE, NODE_CREATE, NODE_DELETE, NODE_SHARE],
    },
];
