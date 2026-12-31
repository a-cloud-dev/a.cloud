use acloud_api::WantedState;
use serde_json::Value;

const SECRETS: &str = "secrets";
const TO_A_SECRET: usize = 4;

pub(crate) fn read(wanted: Value) -> Result<WantedState, String> {
    serde_path_to_error::deserialize(wanted).map_err(|error| {
        let path = error.path().iter().map(ToString::to_string);
        told(&path.collect::<Vec<_>>(), &error.inner().to_string())
    })
}

fn told(path: &[String], reason: &str) -> String {
    let is_in_a_secret = path.get(2).is_some_and(|part| part == SECRETS);
    let shown = if is_in_a_secret {
        &path[..path.len().min(TO_A_SECRET)]
    } else {
        path
    };
    let place = if shown.is_empty() {
        "The file".to_owned()
    } else {
        shown.join(".")
    };
    if reason.starts_with("unknown field") {
        let known = reason.rsplit_once(", expected ").map(|(_, known)| known);
        let known = known.unwrap_or_default().trim_start_matches("one of ");
        return format!("{place} has or is a field that is not known. Known here: {known}.");
    }
    if let Some(field) = reason.strip_prefix("missing field ") {
        return format!("{place} needs the field {field}.");
    }
    format!("{place} has the wrong form.")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::read;

    fn refused(app: &serde_json::Value) -> String {
        read(json!({ "apps": { "mail": app } })).expect_err("refused")
    }

    #[test]
    fn a_mistake_is_named_by_its_place_and_never_by_its_value() {
        for secrets in [
            json!({ "token": "hunter2" }),
            json!({ "token": { "hunter2": 1 } }),
            json!({ "token": { "value": ["hunter2"] } }),
            json!({ "token": { "value": "hunter2", "host": 7 } }),
        ] {
            let said = refused(&json!({ "version": "1.0.0", "secrets": secrets }));
            assert!(said.starts_with("apps.mail.secrets.token"), "{said}");
            assert!(!said.contains("hunter2"), "{said}");
        }
        let all = refused(&json!({ "version": "1.0.0", "secrets": "hunter2" }));
        assert_eq!(all, "apps.mail.secrets has the wrong form.");
    }

    #[test]
    fn a_wrong_and_a_missing_word_are_named() {
        let wrong = refused(&json!({ "version": "1.0.0", "setings": {} }));
        assert!(wrong.contains("setings"), "{wrong}");
        assert!(wrong.contains("`settings`"), "{wrong}");
        let missing = refused(&json!({}));
        assert_eq!(missing, "apps.mail needs the field `version`.");
    }
}
