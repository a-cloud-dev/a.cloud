use super::{
    ActionDef, MANAGE, NODE_CREATE, NODE_DELETE, NODE_READ, NODE_SHARE, NODE_UPDATE,
    SHARE_FEDERATED, SHARE_LINK,
};
use crate::rules::model::Ladder;

pub static ACTIONS: &[ActionDef] = &[
    ActionDef {
        id: SHARE_LINK,
        ladder: Ladder::Site,
        area: "Files",
        summary: "Create links that anyone with the address can open",
        grantable: true,
        bit: 0,
    },
    ActionDef {
        id: MANAGE,
        ladder: Ladder::Site,
        area: "Admin",
        summary: "Edit rules and read the access explainer",
        grantable: false,
        bit: 0,
    },
    ActionDef {
        id: NODE_READ,
        ladder: Ladder::Files,
        area: "Files",
        summary: "Open and download a file or list a folder",
        grantable: true,
        bit: 1,
    },
    ActionDef {
        id: NODE_UPDATE,
        ladder: Ladder::Files,
        area: "Files",
        summary: "Change the content of a file",
        grantable: true,
        bit: 2,
    },
    ActionDef {
        id: NODE_CREATE,
        ladder: Ladder::Files,
        area: "Files",
        summary: "Create files and folders inside a folder",
        grantable: true,
        bit: 4,
    },
    ActionDef {
        id: NODE_DELETE,
        ladder: Ladder::Files,
        area: "Files",
        summary: "Delete, move away or trash a file or folder",
        grantable: true,
        bit: 8,
    },
    ActionDef {
        id: NODE_SHARE,
        ladder: Ladder::Files,
        area: "Files",
        summary: "Share a file or folder with others",
        grantable: true,
        bit: 16,
    },
    ActionDef {
        id: SHARE_FEDERATED,
        ladder: Ladder::Site,
        area: "Files",
        summary: "Share with another server (federation)",
        grantable: true,
        bit: 0,
    },
];
