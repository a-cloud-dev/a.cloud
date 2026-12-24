use serde_json::json;

use crate::harness::{HOSTS, INTERFACES, OTHER};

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

pub fn manifest(plugin: &str) -> serde_json::Value {
    let scopes: Vec<String> = INTERFACES
        .iter()
        .map(|name| format!("acloud:platform/{name}"))
        .collect();
    let mut resources = vec![json!({"kind": "page",
        "actions": ["share", "read", "write", "delete"], "roles": {"reader": ["read"]},
        "live": {"read": "read", "write": "write"}})];
    if plugin == OTHER {
        resources.push(json!({"kind": "calendar", "actions": ["share", "read"]}));
    }
    json!({
        "capabilities": {"scopes": scopes, "http": HOSTS},
        "subscriptions": SUBSCRIBED.map(|(source, name)| json!({"source": source, "name": name})),
        "events": [
            {"name": "page.saved", "subject": "page", "text": {"en": "A page was saved."}},
            {"name": "page.ignored", "subject": "page", "text": {"en": "A page was ignored."}}],
        "notifications": {"shared": {"en": "{title} is shared with you",
            "de": "{title} ist für dich freigegeben"}},
        "jobs": [{"name": "digest"}, {"name": "hourly", "every": "1h"}],
        "resources": resources,
        "secrets": {"key": "Key of the server"},
        "signing": {"ticket_key": {"why": {"en": "Signs tickets"}}},
        "servers": {"requests": {"why": {"en": "Sends your web requests"}, "many": true},
            "mirror": {"why": {"en": "Keeps one copy"}}},
        "config": {"instance": {
            "limit": {"type": "integer", "default": "5"},
            "label": {"type": "text"},
            "token": {"type": "secret"}
        }}
    })
}
