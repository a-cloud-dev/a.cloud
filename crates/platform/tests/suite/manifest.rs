use serde_json::json;

use crate::harness::{HOSTS, INTERFACES};

pub const SUBSCRIBED: [(&str, &str); 9] = [
    ("platform", "file.changed"),
    ("platform", "file.removed"),
    ("platform", "folder.withdrawn"),
    ("notes", "page.saved"),
    ("platform", "person.removed"),
    ("platform", "mail.changed"),
    ("platform", "chat.changed"),
    ("platform", "collection.changed"),
    ("platform", "collection.alarm"),
];

pub const EXPORTS: [&str; 2] = [
    "acloud:platform/search-source@1.0.0",
    "acloud:platform/alarm-handler@1.0.0",
];

pub fn manifest() -> serde_json::Value {
    let scopes: Vec<String> = INTERFACES
        .iter()
        .map(|name| format!("acloud:platform/{name}"))
        .collect();
    json!({
        "capabilities": {"scopes": scopes, "http": HOSTS},
        "subscriptions": SUBSCRIBED.map(|(source, name)| json!({"source": source, "name": name})),
        "events": [
            {"name": "page.saved", "subject": "page", "text": "A page was saved."},
            {"name": "page.ignored", "subject": "page", "text": "A page was ignored."}],
        "notifications": {"shared": {"en": "{title} is shared with you",
            "de": "{title} ist für dich freigegeben"}},
        "jobs": [{"name": "digest"}, {"name": "hourly", "every": "1h"}],
        "resources": [{"kind": "page", "actions": ["share", "read", "write", "delete"],
            "roles": {"reader": ["read"]},
            "live": {"read": "read", "write": "write"}}],
        "config": {"instance": {
            "limit": {"type": "integer", "default": "5"},
            "label": {"type": "text"},
            "token": {"type": "secret"}
        }}
    })
}
