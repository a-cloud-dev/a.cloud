use std::{error::Error, sync::mpsc, thread, time::Duration};

use acloud_plugins::package::{
    build_acpkg, check_tool_input, sha256_hex, verify_component_package,
};
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Map, Value, json};

const MANIFEST: &str = r#"
id = "wiki"
name = "Wiki"
version = "1.0.0"
runtime = "component"
entry = "component.wasm"
[capabilities]
scopes = ["acloud:platform/assistant-tools"]
[[tools]]
name = "save"
about = { en = "Save a page." }
access = "write"
input = "tools/save.json"
"#;

fn is_admitted(schema: &Value) -> Result<bool, Box<dyn Error>> {
    let component = wat::parse_str("(component)")?;
    let text = schema.to_string();
    let files: [(&str, &[u8]); 2] = [
        ("component.wasm", &component),
        ("tools/save.json", text.as_bytes()),
    ];
    let bytes = build_acpkg(MANIFEST, &files)?;
    let signer = SigningKey::from_bytes(&[3; 32]);
    let key = hex::encode(signer.verifying_key().to_bytes());
    let signature = hex::encode(signer.sign(&bytes).to_bytes());
    Ok(verify_component_package(&bytes, &sha256_hex(&bytes), &key, &signature).is_ok())
}

fn within_time<T: Default + Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, answer) = mpsc::channel();
    thread::spawn(move || sender.send(work()));
    let found = answer.recv_timeout(Duration::from_secs(30));
    assert!(found.is_ok(), "the check does not end");
    found.unwrap_or_default()
}

fn admitted(schema: Value) -> bool {
    within_time(move || is_admitted(&schema).unwrap_or(false))
}

fn accepts(schema: Value, input: Value) -> bool {
    within_time(move || check_tool_input(&schema, &input.to_string()).is_ok())
}

fn chain(length: usize, step: impl Fn(Value) -> Value, end: Value) -> Value {
    let mut defs: Map<String, Value> = (0..length)
        .map(|n| {
            let next = json!({"$ref": format!("#/$defs/d{}", n + 1)});
            (format!("d{n}"), step(next))
        })
        .collect();
    defs.insert(format!("d{length}"), end);
    json!({"type": "object", "$ref": "#/$defs/d0", "$defs": defs})
}

fn knots() -> [Value; 4] {
    [
        json!({"type": "object", "$ref": "#"}),
        json!({"type": "object", "$ref": "#/$defs/a", "$defs": {
            "a": {"$ref": "#/$defs/b"}, "b": {"$ref": "#/$defs/a"}}}),
        json!({"type": "object", "allOf": [{"$ref": "#"}]}),
        json!({"type": "object", "not": {"anyOf": [{"$ref": "#"}, {"type": "null"}]}}),
    ]
}

#[test]
fn a_schema_that_refers_to_itself_for_the_same_value_is_refused() {
    for knot in knots() {
        assert!(!admitted(knot.clone()), "{knot}");
        assert!(!accepts(knot.clone(), json!({})), "{knot}");
    }
}

#[test]
fn a_schema_whose_check_grows_without_end_is_refused() {
    let twice = chain(
        30,
        |next| json!({"anyOf": [next, next]}),
        json!({"type": "null"}),
    );
    let long = chain(200, |next| next, json!({"type": "object"}));

    assert!(!admitted(twice.clone()));
    assert!(!accepts(twice, json!({})));
    assert!(!admitted(long));
}

#[test]
fn a_tree_is_checked() {
    let tree = json!({"type": "object", "properties": {
        "child": {"$ref": "#"}, "more": {"type": "array", "items": {"$ref": "#"}}},
        "additionalProperties": false});

    assert!(admitted(tree.clone()));
    assert!(accepts(
        tree.clone(),
        json!({"child": {"more": [{}, {"child": {}}]}})
    ));
    assert!(!accepts(tree, json!({"child": {"other": 1}})));
}

#[test]
fn input_that_takes_too_much_work_to_check_is_refused() {
    let branch = json!({"properties": {"c": {"$ref": "#"}}, "required": ["x"]});
    let forked = json!({"type": "object", "anyOf": [branch, branch]});
    let deep = (0..30).fold(json!({}), |inner, _| json!({"c": inner}));

    assert!(admitted(forked.clone()));
    assert!(accepts(forked.clone(), json!({"x": 1, "c": {"x": 1}})));
    assert!(!accepts(forked, deep));
}

#[test]
fn a_long_way_down_a_tree_stays_within_the_stack() {
    let mut schema = chain(
        20,
        |next| json!({"allOf": [next]}),
        json!({"type": "object"}),
    );
    schema["$defs"]["d20"]["properties"] = json!({"c": {"$ref": "#"}});
    let deep = (0..30).fold(json!({}), |inner, _| json!({"c": inner}));

    assert!(admitted(schema.clone()));
    assert!(accepts(schema, deep));
}

#[test]
fn a_schema_that_cannot_be_followed_is_refused() {
    let dynamic = [
        json!({"type": "object", "$dynamicRef": "#"}),
        json!({"type": "object", "$defs": {"a": {"$anchor": "a"}}, "$ref": "#a"}),
        json!({"type": "object", "properties": {"a": {"$id": "urn:a"}}}),
        json!({"type": "object", "unevaluatedProperties": false}),
        json!({"type": "object", "$schema": "http://json-schema.org/draft-04/schema#"}),
        json!({"type": "object", "$ref": "#/$defs/missing"}),
    ];
    for schema in dynamic {
        assert!(!admitted(schema.clone()), "{schema}");
    }
    let named = json!({"type": "object", "properties": {"$id": {"type": "string"}},
        "$schema": "https://json-schema.org/draft/2020-12/schema"});
    assert!(admitted(named));
}
