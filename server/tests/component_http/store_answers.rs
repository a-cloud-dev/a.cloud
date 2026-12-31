use serde_json::{Value, json};

pub fn edges(view: &Value) -> Value {
    view["connections"]
        .as_array()
        .expect("connections")
        .iter()
        .map(|connection| connection["edge"].clone())
        .collect()
}

pub fn wanted(version: &Value) -> Vec<Value> {
    version["permissions"]
        .as_array()
        .expect("permissions")
        .iter()
        .map(|view| view["permission"].clone())
        .collect()
}

pub fn confirming(offer: &Value) -> Value {
    let each = |list: &str, part: &str| -> Vec<Value> {
        offer[list]
            .as_array()
            .expect("a list")
            .iter()
            .map(|view| view[part].clone())
            .collect()
    };
    json!({
        "registryId": offer["registryId"],
        "sha256": offer["sha256"],
        "expectedRevision": offer["revision"],
        "permissions": each("permissions", "permission"),
        "connections": each("connections", "edge"),
        "choices": [],
        "subscriptions": heard(offer),
        "turnOn": offer["turnsOn"],
    })
}

pub fn heard(offer: &Value) -> Vec<Value> {
    offer["subscriptions"]
        .as_array()
        .expect("subscriptions")
        .iter()
        .filter(|view| view["isAvailable"] == true)
        .map(|view| view["subscription"].clone())
        .collect()
}
