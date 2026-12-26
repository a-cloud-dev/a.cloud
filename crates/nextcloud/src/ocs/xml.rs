use serde_json::Value;

pub fn document(envelope: &Value) -> String {
    let mut out = String::from("<?xml version=\"1.0\"?>\n");
    if let Value::Object(root) = envelope {
        for (name, value) in root {
            element(&mut out, name, value);
        }
    }
    out
}

fn element(out: &mut String, name: &str, value: &Value) {
    out.push('<');
    out.push_str(name);
    out.push('>');
    match value {
        Value::Object(fields) => {
            for (key, child) in fields {
                element(out, &tag(key), child);
            }
        }
        Value::Array(items) => {
            for item in items {
                element(out, "element", item);
            }
        }
        Value::String(text) => escape(out, text),
        Value::Number(number) => out.push_str(&number.to_string()),
        Value::Bool(true) => out.push('1'),
        Value::Bool(false) | Value::Null => {}
    }
    out.push_str("</");
    out.push_str(name);
    out.push('>');
}

fn tag(key: &str) -> String {
    let valid = !key.is_empty()
        && key.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.')
        })
        && !key.starts_with(|first: char| first.is_ascii_digit());
    if valid {
        key.to_owned()
    } else {
        format!(
            "n{}",
            key.replace(|character: char| !character.is_ascii_alphanumeric(), "_")
        )
    }
}

pub fn escape(out: &mut String, text: &str) {
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::document;

    #[test]
    fn renders_objects_lists_and_escapes_text() {
        let xml = document(
            &json!({"ocs": {"meta": {"status": "ok"}, "data": [{"label": "a&b"}], "flag": true, "off": false}}),
        );

        assert!(xml.contains("<status>ok</status>"));
        assert!(xml.contains("<data><element><label>a&amp;b</label></element></data>"));
        assert!(xml.contains("<flag>1</flag><off></off>") || xml.contains("<flag>1</flag>"));
    }
}
