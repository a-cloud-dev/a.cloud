use super::{
    MANAGE, NODE_CREATE, NODE_DELETE, NODE_READ, NODE_SHARE, NODE_UPDATE, RoleDef, SHARE_FEDERATED,
    SHARE_LINK,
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
        ladder: Ladder::Chat,
        name: "member",
        level: 1,
        summary: "Read and write in a room",
        actions: &["chat.room.read", "chat.room.send"],
    },
    RoleDef {
        ladder: Ladder::Chat,
        name: "moderator",
        level: 2,
        summary: "Also moderate the room",
        actions: &["chat.room.read", "chat.room.send", "chat.room.moderate"],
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
