use crate::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ladder {
    Site,
    Wiki,
    Projects,
    Chat,
    Calls,
    Mail,
    Collections,
    Files,
    Plugins,
}

impl Ladder {
    pub const ALL: [Self; 8] = [
        Self::Site,
        Self::Wiki,
        Self::Projects,
        Self::Chat,
        Self::Calls,
        Self::Mail,
        Self::Collections,
        Self::Files,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Site => "site",
            Self::Wiki => "wiki",
            Self::Projects => "projects",
            Self::Chat => "chat",
            Self::Calls => "calls",
            Self::Mail => "mail",
            Self::Collections => "collections",
            Self::Files => "files",
            Self::Plugins => "plugins",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Site => "Site",
            Self::Wiki => "Wiki",
            Self::Projects => "Projects",
            Self::Chat => "Chat",
            Self::Calls => "Calls",
            Self::Mail => "Mail",
            Self::Collections => "Calendars and contacts",
            Self::Files => "Files",
            Self::Plugins => "Plugins",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|ladder| ladder.as_str() == text)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    System,
    Space,
    Page,
    Project,
    Room,
    Call,
    Mailbox,
    Collection,
    Node,
    Plugin,
}

impl Kind {
    pub const ALL: [Self; 10] = [
        Self::System,
        Self::Space,
        Self::Page,
        Self::Project,
        Self::Room,
        Self::Call,
        Self::Mailbox,
        Self::Collection,
        Self::Node,
        Self::Plugin,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Space => "space",
            Self::Page => "page",
            Self::Project => "project",
            Self::Room => "room",
            Self::Call => "call",
            Self::Mailbox => "mailbox",
            Self::Collection => "collection",
            Self::Node => "node",
            Self::Plugin => "plugin",
        }
    }

    pub const fn ladder(self) -> Ladder {
        match self {
            Self::System => Ladder::Site,
            Self::Space | Self::Page => Ladder::Wiki,
            Self::Project => Ladder::Projects,
            Self::Room => Ladder::Chat,
            Self::Call => Ladder::Calls,
            Self::Mailbox => Ladder::Mail,
            Self::Collection => Ladder::Collections,
            Self::Node => Ladder::Files,
            Self::Plugin => Ladder::Plugins,
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == text)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Resource {
    pub kind: Kind,
    pub id: i64,
}

impl Resource {
    pub const SYSTEM: Self = Self {
        kind: Kind::System,
        id: 0,
    };

    pub const fn space(id: i64) -> Self {
        Self {
            kind: Kind::Space,
            id,
        }
    }

    pub const fn page(id: i64) -> Self {
        Self {
            kind: Kind::Page,
            id,
        }
    }

    pub const fn call(id: i64) -> Self {
        Self {
            kind: Kind::Call,
            id,
        }
    }

    pub const fn project(id: i64) -> Self {
        Self {
            kind: Kind::Project,
            id,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Principal {
    User(i64),
    Group(i64),
}

impl Principal {
    pub const fn kind(self) -> &'static str {
        match self {
            Self::User(_) => "user",
            Self::Group(_) => "group",
        }
    }

    pub const fn id(self) -> i64 {
        match self {
            Self::User(id) | Self::Group(id) => id,
        }
    }

    pub fn parse(kind: &str, id: i64) -> Result<Self> {
        match kind {
            "user" => Ok(Self::User(id)),
            "group" => Ok(Self::Group(id)),
            _ => Err(Error::invalid("principal", "use user or group")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Allow,
    Deny,
}

impl Effect {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
        }
    }

    pub fn parse(text: &str) -> Result<Self> {
        match text {
            "allow" => Ok(Self::Allow),
            "deny" => Ok(Self::Deny),
            _ => Err(Error::invalid("effect", "use allow or deny")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Condition {
    Always,
    RoleBelow(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub effect: Effect,
    pub actions: Vec<String>,
    pub principal: Option<Principal>,
    pub scope: Option<Resource>,
    pub condition: Condition,
    pub enabled: bool,
    pub builtin: Option<String>,
    pub created_by: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleFields {
    pub name: String,
    pub description: String,
    pub effect: Effect,
    pub actions: Vec<String>,
    pub principal: Option<Principal>,
    pub scope: Option<Resource>,
    pub condition: Condition,
    pub enabled: bool,
}
