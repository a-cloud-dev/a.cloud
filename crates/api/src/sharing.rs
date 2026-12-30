use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::account::Person;
use crate::admin::GroupView;
use crate::files::FileEntry;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Viewer,
    Editor,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
#[serde(tag = "kind")]
pub enum ShareGrantee {
    User {
        person: Person,
    },
    #[serde(rename_all = "camelCase")]
    Group {
        #[ts(type = "number")]
        id: i64,
        name: String,
    },
    #[serde(rename_all = "camelCase")]
    Link {
        url: String,
        has_password: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ShareView {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub node_id: i64,
    pub grantee: ShareGrantee,
    pub role: Role,
    #[ts(type = "number | null")]
    pub expires_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
#[serde(tag = "kind")]
pub enum NewShareGrantee {
    User {
        #[ts(type = "number")]
        id: i64,
    },
    Group {
        #[ts(type = "number")]
        id: i64,
    },
    Link,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct CreateShareRequest {
    pub grantee: NewShareGrantee,
    pub role: Role,
    #[ts(type = "number | null")]
    pub expires_at: Option<i64>,
    pub password: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
#[serde(tag = "kind")]
pub enum PasswordUpdate {
    Keep,
    Clear,
    Set { password: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct UpdateShareRequest {
    pub role: Role,
    #[ts(type = "number | null")]
    pub expires_at: Option<i64>,
    pub password: PasswordUpdate,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct SharePerson {
    #[ts(type = "number")]
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub title: String,
    pub department: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct LinkRules {
    pub password_required: bool,
    #[ts(type = "number | null")]
    pub expiry_days: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct ShareTargets {
    pub people: Vec<SharePerson>,
    pub groups: Vec<GroupView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PublicShare {
    pub needs_password: bool,
    pub entry: Option<FileEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "api.ts")]
#[serde(rename_all = "camelCase")]
pub struct PublicPasswordRequest {
    pub password: String,
}
