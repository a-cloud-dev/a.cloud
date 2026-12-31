use acloud_api::WantedState;
use serde_json::{Map, Value};

use crate::services::app_file::form;

type Read<T> = Result<T, Vec<String>>;

pub(super) struct Written {
    pub(super) manager: Option<String>,
    pub(super) wanted: WantedState,
}

fn secrets_of(app: &mut Value) -> impl Iterator<Item = (&String, &mut Value)> {
    let secrets = app.get_mut("secrets").and_then(Value::as_object_mut);
    secrets.into_iter().flatten()
}

fn is_variable(name: &str) -> bool {
    let is_letter = |one: char| one.is_ascii_uppercase() || one == '_';
    name.starts_with(is_letter)
        && name
            .chars()
            .all(|one| is_letter(one) || one.is_ascii_digit())
}

fn misplaced(text: &str, error: &toml::de::Error) -> String {
    let before = error.span().and_then(|span| text.get(..span.start));
    match before {
        Some(before) => {
            let line = before.matches('\n').count() + 1;
            format!("Line {line} of the file is not valid TOML.")
        }
        None => "The file is not valid TOML.".to_owned(),
    }
}

fn with_value(
    secret: &mut Map<String, Value>,
    (app, name): (&str, &str),
    read: &impl Fn(&str) -> Option<String>,
) -> Result<(), String> {
    if secret.contains_key("value") {
        return Err(format!(
            "The secret {name} of {app} stands in the file. Write env = \"NAME\" and set it there."
        ));
    }
    let Some(variable) = secret.remove("env") else {
        return Ok(());
    };
    let variable = variable.as_str().filter(|name| is_variable(name));
    let variable = variable.ok_or_else(|| {
        format!("env at the secret {name} of {app} must name a variable, such as MAIL_TOKEN.")
    })?;
    let value = read(variable).filter(|value| !value.is_empty());
    let value =
        value.ok_or_else(|| format!("{variable} is not set. {app} needs it for {name}."))?;
    secret.insert("value".to_owned(), Value::from(value));
    Ok(())
}

pub(super) fn read(text: &str, variable: impl Fn(&str) -> Option<String>) -> Read<Written> {
    let mut value: Value = toml::from_str(text).map_err(|error| vec![misplaced(text, &error)])?;
    let manager = value.as_object_mut().and_then(|all| all.remove("manager"));
    if manager.as_ref().is_some_and(|name| !name.is_string()) {
        return Err(vec!["manager must be a name in quotes.".to_owned()]);
    }
    let mut wrong = Vec::new();
    let apps = value.get_mut("apps").and_then(Value::as_object_mut);
    for (id, app) in apps.into_iter().flatten() {
        for (name, secret) in secrets_of(app) {
            let Some(secret) = secret.as_object_mut() else {
                continue;
            };
            if let Err(sentence) = with_value(secret, (id, name), &variable) {
                wrong.push(sentence);
            }
        }
    }
    if !wrong.is_empty() {
        return Err(wrong);
    }
    let wanted = form::read(value).map_err(|sentence| vec![sentence])?;
    Ok(Written {
        manager: manager.and_then(|name| name.as_str().map(str::to_owned)),
        wanted,
    })
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => true,
        Value::Array(all) => all.is_empty(),
        Value::Object(all) => all.is_empty(),
        _ => false,
    }
}

fn variable_for(app: &str, name: &str) -> String {
    format!("{app}_{name}")
        .chars()
        .map(|one| {
            if one.is_ascii_alphanumeric() {
                one.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

pub(super) fn write(state: &WantedState) -> Read<String> {
    let failed = |error: String| vec![error];
    let mut value = serde_json::to_value(state).map_err(|error| failed(error.to_string()))?;
    let apps = value.get_mut("apps").and_then(Value::as_object_mut);
    for (id, app) in apps.into_iter().flatten() {
        for (name, secret) in secrets_of(app) {
            if let Some(secret) = secret.as_object_mut() {
                secret.remove("value");
                secret.insert("env".to_owned(), Value::from(variable_for(id, name)));
            }
        }
        if let Some(app) = app.as_object_mut() {
            app.retain(|name, value| name == "enabled" || !is_empty(value));
            if app.get("enabled") == Some(&Value::Bool(true)) {
                app.remove("enabled");
            }
        }
    }
    if let Some(all) = value.as_object_mut() {
        all.retain(|_, value| !is_empty(value));
    }
    toml::to_string_pretty(&value).map_err(|error| failed(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"
manager = "home"
set = "office"

[sources.official]
name = "a.cloud"
url = "https://apps.example.org/index.json"
public_key = "00"

[apps.chat]
version = "0.4.0"
permissions = ["files", "notifications"]
connections = ["contacts"]
settings = { retention_days = 365 }

[apps.mail]
version = "0.8.0"
enabled = false
secrets.token = { env = "MAIL_TOKEN", host = "mail.example.org" }

[[apps.mail.servers]]
need = "incoming"
host = "mail.example.org"
port = 993
"#;

    fn environment(name: &str) -> Option<String> {
        (name == "MAIL_TOKEN" || name == "MAIL_TOKEN_2").then(|| "test-only-9d2f".to_owned())
    }

    #[test]
    fn a_file_is_read_with_its_secrets_from_the_environment() {
        let Written { manager, wanted } = read(FILE, environment).expect("a file");

        assert_eq!(manager.as_deref(), Some("home"));
        assert_eq!(wanted.apps["chat"].settings["retention_days"], 365);
        assert!(wanted.apps["chat"].enabled);
        let secret = &wanted.apps["mail"].secrets["token"];
        assert_eq!(secret.value.as_deref(), Some("test-only-9d2f"));
        assert_eq!(secret.host, "mail.example.org");
    }

    #[test]
    fn a_missing_variable_and_a_secret_in_the_file_are_refused_without_the_value() {
        let missing = read(FILE, |_| None).err().expect("missing");
        assert_eq!(missing, ["MAIL_TOKEN is not set. mail needs it for token."]);
        let written = FILE.replace("env = \"MAIL_TOKEN\"", "value = \"hunter2\"");
        let refused = read(&written, environment).err().expect("refused");
        assert!(refused[0].starts_with("The secret token of mail stands in the file."));
        assert!(!refused[0].contains("hunter2"));
    }

    #[test]
    fn a_written_file_reads_as_the_same_state_and_holds_no_secret() {
        let read_once = read(FILE, environment).expect("a file").wanted;

        let text = write(&read_once).expect("a text");

        assert!(!text.contains("test-only-9d2f"), "{text}");
        assert_eq!(
            read(&text, environment).expect("the same").wanted,
            read_once
        );
    }

    #[test]
    fn no_mistake_shows_a_secret() {
        for (secret, said) in [
            (
                "secrets.token = \"hunter2",
                "Line 3 of the file is not valid TOML.",
            ),
            (
                "secrets.token = \"hunter2\"",
                "apps.mail.secrets.token has the wrong form.",
            ),
            (
                "secrets.token = { env = \"hunter2\" }",
                "env at the secret token of mail",
            ),
        ] {
            let text = format!("[apps.mail]\nversion = \"1.0.0\"\n{secret}\n");
            let wrong = read(&text, environment).err().expect("refused").concat();
            assert!(wrong.starts_with(said), "{wrong}");
            assert!(!wrong.contains("hunter2"), "{wrong}");
        }
    }

    #[test]
    fn an_unknown_word_is_named() {
        let wrong = read("[apps.chat]\nversion = \"1\"\nsetings = {}\n", environment);
        assert!(wrong.err().expect("refused")[0].contains("setings"));
    }
}
