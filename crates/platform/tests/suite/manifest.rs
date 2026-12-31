use serde_json::json;

use crate::harness::{HOSTS, INTERFACES};

pub const SUBSCRIBED: [(&str, &str); 10] = [
    ("platform", "file.changed"),
    ("platform", "file.removed"),
    ("platform", "folder.withdrawn"),
    ("notes", "page.saved"),
    ("platform", "person.removed"),
    ("platform", "group.changed"),
    ("platform", "thing.handed-over"),
    ("platform", "thing.deleted"),
    ("platform", "reads.changed"),
    ("platform", "reading.ended"),
];

pub const EXPORTS: [&str; 1] = ["acloud:platform/search-source@1.0.0"];

pub fn manifest() -> serde_json::Value {
    let scopes: Vec<String> = INTERFACES
        .iter()
        .map(|name| format!("acloud:platform/{name}"))
        .collect();
    let resources = vec![
        json!({"kind": "page",
        "actions": ["share", "read", "write", "delete"], "to_see": "read", "roles": {"reader": ["read"]},
        "live": {"read": "read", "write": "write"}}),
        json!({"kind": "list", "actions": ["share", "read"], "to_see": "read", "live": "guarded"}),
    ];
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
        "reads_all": [{"kinds": ["application/pdf", "image/*"],
            "why": {"en": "Shows your documents"}}],
        "peers": {"optional": ["other", "absent"], "listens": ["notes"]},
        "connects": {"mailbox": {"ports": [993, 587], "hosts": "any",
                "why": {"en": "Fetches mail"}},
            "relay": {"ports": [25], "hosts": ["*.relay.test"], "why": {"en": "Sends mail"}}},
        "secrets": {"key": "Key of the server"},
        "signing": {"ticket_key": {"why": {"en": "Signs tickets"}},
            "mail-a": {"kind": "rsa-sha256", "why": {"en": "Signs mail"}},
            "mail-b": {"kind": "rsa-sha256", "why": {"en": "Signs mail"}},
            "unasked": {"kind": "rsa-sha256", "why": {"en": "Was not allowed"}}},
        "servers": {"requests": {"why": {"en": "Sends your web requests"}, "many": true},
            "mirror": {"why": {"en": "Keeps one copy"}}},
        "config": {"instance": {
            "limit": {"type": "integer", "default": "5"},
            "label": {"type": "text"},
            "token": {"type": "secret"}
        }}
    })
}
