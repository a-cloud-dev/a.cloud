use std::collections::HashMap;

use acloud_core::Cloud;
use acloud_files::shares::{name_of, told};
use acloud_people::groups::Which;
use laravel::http::Request;
use serde_json::Value;

use crate::identity::trail::Matched;
use crate::support::groups_of;

const LINK: &str = "public link";
const OCS_PERSON: &str = "0";
const OCS_GROUP: &str = "1";
const OCS_LINK: &str = "3";

#[derive(Debug, Default)]
pub struct Shared {
    pub name: Option<String>,
    pub receiver: Option<String>,
}

pub async fn shared(cloud: &Cloud, matched: &Matched, request: &Request) -> Shared {
    let found = match (matched.object, matched.id.parse::<i64>()) {
        ("share", Ok(id)) => existing(cloud, id).await,
        ("file", Ok(id)) => begun(cloud, id, request).await,
        ("file", Err(_)) => Ok(asked_by_a_client(request)),
        _ => return Shared::default(),
    };
    found.unwrap_or_else(|error| {
        tracing::warn!(%error, "the trail does not name what was shared");
        Shared::default()
    })
}

async fn existing(cloud: &Cloud, id: i64) -> acloud_base::Result<Shared> {
    let found = told(&mut *cloud.base.connection().await?, id).await?;
    Ok(found.map_or_else(Shared::default, |told| Shared {
        name: Some(told.name),
        receiver: Some(told.receiver),
    }))
}

async fn begun(cloud: &Cloud, node: i64, request: &Request) -> acloud_base::Result<Shared> {
    let name = name_of(&mut *cloud.base.connection().await?, node).await?;
    let body: Value = request
        .content()
        .and_then(|bytes| serde_json::from_slice(bytes).ok())
        .unwrap_or_default();
    let grantee = &body["grantee"];
    let receiver = match (grantee["kind"].as_str(), grantee["id"].as_i64()) {
        (Some("user"), Some(id)) => cloud.users.find(id).await.ok().map(|user| user.username),
        (Some("group"), Some(id)) => groups_of(cloud, Which::All)
            .await
            .ok()
            .and_then(|groups| groups.into_iter().find(|group| group.id == id))
            .map(|group| group.name),
        (Some("link"), _) => Some(LINK.to_owned()),
        _ => None,
    };
    Ok(Shared { name, receiver })
}

fn asked_by_a_client(request: &Request) -> Shared {
    let fields = fields_of(request);
    let name = fields.get("path").map(|path| {
        let name = path.trim_end_matches('/').rsplit('/').next();
        name.unwrap_or_default().to_owned()
    });
    let receiver = match fields.get("shareType").map(String::as_str) {
        Some(OCS_PERSON | OCS_GROUP) => fields.get("shareWith").cloned(),
        Some(OCS_LINK) => Some(LINK.to_owned()),
        _ => None,
    };
    Shared {
        name: name.filter(|name| !name.is_empty()),
        receiver,
    }
}

fn fields_of(request: &Request) -> HashMap<String, String> {
    let Some(bytes) = request.content() else {
        return HashMap::new();
    };
    match serde_json::from_slice(bytes) {
        Ok(Value::Object(fields)) => fields
            .into_iter()
            .map(|(name, value)| match value {
                Value::String(text) => (name, text),
                other => (name, other.to_string()),
            })
            .collect(),
        _ => url::form_urlencoded::parse(bytes).into_owned().collect(),
    }
}
