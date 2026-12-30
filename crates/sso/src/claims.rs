use acloud_people::identity::{Provider, SsoClaims};
use serde_json::{Map, Value};

const MAX_GROUPS: usize = 500;

pub fn lookup<'a>(claims: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    if let Some(value) = claims.get(path) {
        return Some(value);
    }
    let mut parts = path.split('.');
    let mut current = claims.get(parts.next()?)?;
    for part in parts {
        current = current.get(part)?;
    }
    Some(current)
}

pub fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => text
            .split([',', ' '])
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect(),
        Value::Array(items) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_owned))
            .take(MAX_GROUPS)
            .collect(),
        Value::Object(map) => map.keys().take(MAX_GROUPS).cloned().collect(),
        _ => Vec::new(),
    }
}

pub fn is_true(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(text)) => matches!(text.as_str(), "true" | "1"),
        Some(Value::Number(number)) => number.as_i64() == Some(1),
        _ => false,
    }
}

pub fn text(claims: &Map<String, Value>, path: &str) -> Option<String> {
    lookup(claims, path)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

pub fn parse_quota(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().filter(|bytes| *bytes >= 0),
        Value::String(text) => parse_quota_text(text),
        _ => None,
    }
}

fn parse_quota_text(text: &str) -> Option<i64> {
    let text = text.trim().to_lowercase();
    let split = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let amount: f64 = number.parse().ok()?;
    let power = match unit.trim() {
        "" | "b" => 0,
        "k" | "kb" | "kib" => 1,
        "m" | "mb" | "mib" => 2,
        "g" | "gb" | "gib" => 3,
        "t" | "tb" | "tib" => 4,
        _ => return None,
    };
    let bytes = (amount * 1024_f64.powi(power)).round();
    (bytes.is_finite() && (0.0..9.0e18).contains(&bytes)).then_some(bytes as i64)
}

pub fn map(provider: &Provider, issuer: &str, claims: &Map<String, Value>) -> Option<SsoClaims> {
    let subject = claims.get("sub").and_then(Value::as_str)?.to_owned();
    let email = text(claims, &provider.claim_email);
    let verified = is_true(claims.get("email_verified")) || is_true(claims.get("xms_edov"));
    let groups = provider
        .claim_groups
        .as_deref()
        .map(|claim| lookup(claims, claim).map(strings).unwrap_or_default());
    let is_admin = provider.claim_admin.as_deref().map(|claim| {
        let value = lookup(claims, claim);
        if provider.admin_values.is_empty() {
            return is_true(value);
        }
        value.map(strings).is_some_and(|found| {
            found
                .iter()
                .any(|item| provider.admin_values.contains(item))
        })
    });

    let optional = |claim: Option<&str>| claim.and_then(|claim| text(claims, claim));

    Some(SsoClaims {
        issuer: issuer.to_owned(),
        subject,
        username: text(claims, &provider.claim_username),
        display_name: text(claims, &provider.claim_display_name),
        email_verified: email.is_some() && verified,
        email,
        quota_bytes: provider
            .claim_quota
            .as_deref()
            .and_then(|claim| lookup(claims, claim))
            .and_then(parse_quota),
        groups,
        is_admin,
        title: optional(provider.claim_title.as_deref()),
        department: optional(provider.claim_department.as_deref()),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn object(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn finds_dotted_paths_and_literal_urls() {
        let claims = object(json!({
            "realm_access": {"roles": ["admin"]},
            "https://example.com/roles": ["x"],
        }));
        assert_eq!(
            lookup(&claims, "realm_access.roles"),
            Some(&json!(["admin"]))
        );
        assert_eq!(
            lookup(&claims, "https://example.com/roles"),
            Some(&json!(["x"]))
        );
        assert_eq!(lookup(&claims, "realm_access.missing"), None);
    }

    #[test]
    fn reads_groups_from_arrays_strings_and_zitadel_objects() {
        assert_eq!(strings(&json!(["/staff", "ops"])), vec!["/staff", "ops"]);
        assert_eq!(strings(&json!("a, b c")), vec!["a", "b", "c"]);
        assert_eq!(
            strings(&json!({"admin": {"1": "org"}, "user": {}})),
            vec!["admin", "user"]
        );
    }

    #[test]
    fn parses_quotas_with_units() {
        assert_eq!(parse_quota(&json!(1024)), Some(1024));
        assert_eq!(parse_quota(&json!("5 GB")), Some(5 * 1024 * 1024 * 1024));
        assert_eq!(parse_quota(&json!("1.5 MB")), Some(1_572_864));
        assert_eq!(parse_quota(&json!("lots")), None);
        assert_eq!(parse_quota(&json!(-4)), None);
    }

    #[test]
    fn microsoft_verification_claim_counts_as_verified() {
        assert!(is_true(Some(&json!("1"))));
        assert!(is_true(Some(&json!(true))));
        assert!(!is_true(Some(&json!("false"))));
        assert!(!is_true(None));
    }
}
