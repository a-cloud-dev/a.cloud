use serde_json::json;

use crate::harness::INTERFACES;

pub fn manifest() -> serde_json::Value {
    let scopes: Vec<String> = INTERFACES
        .iter()
        .map(|name| format!("acloud:platform/{name}"))
        .collect();
    json!({
        "capabilities": {"scopes": scopes},
        "subscriptions": [{"source": "notes", "name": "page.saved"},
            {"source": "platform", "name": "person.removed"},
            {"source": "platform", "name": "mail.changed"},
            {"source": "platform", "name": "chat.changed"}],
        "events": [
            {"name": "page.saved", "subject": "page", "text": "A page was saved."},
            {"name": "page.ignored", "subject": "page", "text": "A page was ignored."}],
        "notifications": {"shared": {"en": "{title} is shared with you",
            "de": "{title} ist für dich freigegeben"}},
        "jobs": [{"name": "digest"}, {"name": "hourly", "every": "1h"}],
        "resources": [{"kind": "page", "actions": ["share", "read", "write", "delete"],
            "roles": {"reader": ["read"]}}],
        "config": {"instance": {
            "limit": {"type": "integer", "default": "5"},
            "label": {"type": "text"},
            "token": {"type": "secret"}
        }}
    })
}
