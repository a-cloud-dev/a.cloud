use std::collections::BTreeMap;
use std::net::IpAddr;

use ipnet::IpNet;
use serde::{Deserialize, Serialize};

use crate::net::innermost;

pub const SUITE_APPS: [&str; 6] = ["files", "chat", "contacts", "mail", "ai", "admin"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetKind {
    App,
    Plugin,
}

impl TargetKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Plugin => "plugin",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "app" => Some(Self::App),
            "plugin" => Some(Self::Plugin),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutsideUi {
    Hide,
    #[default]
    Lock,
}

impl OutsideUi {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hide => "hide",
            Self::Lock => "lock",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "hide" => Some(Self::Hide),
            "lock" => Some(Self::Lock),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkZone {
    pub id: String,
    pub label: String,
    pub rank: i32,
    pub cidrs: Vec<String>,
    pub proxy_header_value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExposurePolicy {
    pub target_kind: TargetKind,
    pub target_id: String,
    pub min_zone_id: String,
    pub outside_ui: OutsideUi,
    pub mask_metadata: bool,
    pub allow_cross_zone_write_only: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustContext {
    pub zone_id: String,
    pub zone_label: String,
    pub rank: i32,
    pub bound_by_container: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessDecision {
    Allowed,
    Locked {
        required_zone: String,
        zone_label: String,
        mask_metadata: bool,
    },
    Hidden {
        required_zone: String,
        zone_label: String,
        mask_metadata: bool,
    },
}

impl AccessDecision {
    pub const fn is_allowed(&self) -> bool {
        matches!(self, Self::Allowed)
    }

    pub fn restriction(&self) -> Option<(&str, &str, bool)> {
        match self {
            Self::Allowed => None,
            Self::Locked {
                required_zone,
                zone_label,
                mask_metadata,
            }
            | Self::Hidden {
                required_zone,
                zone_label,
                mask_metadata,
            } => Some((required_zone.as_str(), zone_label.as_str(), *mask_metadata)),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ZoneSnapshot {
    pub zones: Vec<NetworkZone>,
    pub policies: BTreeMap<(TargetKind, String), ExposurePolicy>,
    pub refused: Vec<IpNet>,
}

impl ZoneSnapshot {
    pub fn is_refused(&self, address: IpAddr) -> bool {
        let inner = innermost(address);
        let holds = |range: &IpNet| range.contains(&address) || range.contains(&inner);
        self.refused.iter().any(holds)
    }
}
