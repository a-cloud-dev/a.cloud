use crate::{Error, Result};

const MARKER: &str = "_shared_by_";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Busy,
    View,
    Edit,
    Manage,
    Owner,
}

impl Role {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "busy" => Some(Self::Busy),
            "view" => Some(Self::View),
            "edit" => Some(Self::Edit),
            "manage" => Some(Self::Manage),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Busy => "busy",
            Self::View => "view",
            Self::Edit => "edit",
            Self::Manage => "manage",
            Self::Owner => "owner",
        }
    }

    pub const fn level(self) -> i32 {
        match self {
            Self::Busy => 1,
            Self::View => 2,
            Self::Edit => 3,
            Self::Manage => 4,
            Self::Owner => 5,
        }
    }

    pub const fn sees_details(self) -> bool {
        matches!(self, Self::View | Self::Edit | Self::Manage | Self::Owner)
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

#[derive(Clone, Debug)]
pub struct Target {
    pub owner: i64,
    pub owner_name: Option<String>,
    pub uri: String,
    pub role: Role,
    pub grants: Grants,
    pub home: String,
}

impl Target {
    pub fn require_write(&self) -> Result<()> {
        if self.grants.write {
            Ok(())
        } else {
            Err(Error::Forbidden)
        }
    }
}

pub fn home_uri(uri: &str, owner_username: &str) -> String {
    format!("{uri}{MARKER}{owner_username}")
}

pub fn split_home_uri(home: &str) -> Option<(&str, &str)> {
    home.rsplit_once(MARKER)
        .filter(|(uri, owner)| !uri.is_empty() && !owner.is_empty())
}
