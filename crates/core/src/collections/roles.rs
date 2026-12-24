const MARKER: &str = "_shared_by_";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    View,
    Edit,
    Manage,
    Owner,
}

impl Role {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "view" => Some(Self::View),
            "edit" => Some(Self::Edit),
            "manage" => Some(Self::Manage),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::View => "view",
            Self::Edit => "edit",
            Self::Manage => "manage",
            Self::Owner => "owner",
        }
    }

    pub const fn level(self) -> i32 {
        match self {
            Self::View => 1,
            Self::Edit => 2,
            Self::Manage => 3,
            Self::Owner => 4,
        }
    }

    pub const fn can_write(self) -> bool {
        matches!(self, Self::Edit | Self::Manage | Self::Owner)
    }

    pub const fn can_manage(self) -> bool {
        matches!(self, Self::Manage | Self::Owner)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grants {
    pub details: bool,
    pub write: bool,
    pub manage: bool,
}

pub fn home_uri(uri: &str, owner_username: &str) -> String {
    format!("{uri}{MARKER}{owner_username}")
}

pub fn split_home_uri(home: &str) -> Option<(&str, &str)> {
    home.rsplit_once(MARKER)
        .filter(|(uri, owner)| !uri.is_empty() && !owner.is_empty())
}
