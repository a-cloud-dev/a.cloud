use std::error::Error;

use acloud_plugins::{
    error::PluginError,
    package::{ComponentAdmission, build_acpkg, sha256_hex, verify_component_package},
};
use ed25519_dalek::{Signer, SigningKey};

const BASE: &str = r#"
id = "projects"
name = "Projects"
version = "1.0.0"
runtime = "component"
entry = "component.wasm"
"#;

const WRITTEN_BY_THE_SDK: &str = r#"
names = { en = "Projects" }
summaries = { en = "Plan work." }
descriptions = { en = "Plan work together." }
[[screenshots]]
file = "assets/board.png"
alt = { en = "A board" }
[[changelog]]
version = "1.0.0"
date = "2026-12-22"
entries = { en = ["First version."] }
[capabilities]
scopes = ["acloud:platform/events"]
http = ["api.example.org"]
[[resources]]
kind = "item"
actions = ["view", "edit"]
[[subscriptions]]
source = "platform"
name = "person.removed"
[[jobs]]
name = "remind"
daily = "03:00"
[[jobs]]
name = "sweep"
every = "15m"
[[jobs]]
name = "import"
[peers]
optional = ["contacts"]
[secrets]
api_key = "Key of the service"
[notifications.assigned]
en = "{title} is yours"
de = "{title} gehört dir"
"#;

const LISTENER: &str = include_str!("fixtures/sdk-c01af24/listener.toml");
const PUBLISHER: &str = include_str!("fixtures/sdk-c01af24/publisher.toml");
const EVENT_LIST: &[u8] = include_bytes!("fixtures/sdk-c01af24/events.toml");

fn admit(manifest: &str) -> Result<Result<ComponentAdmission, PluginError>, Box<dyn Error>> {
    let component = wat::parse_str("(component)")?;
    let files: [(&str, &[u8]); 2] = [("component.wasm", &component), ("events.toml", EVENT_LIST)];
    let bytes = build_acpkg(manifest, &files)?;
    let signer = SigningKey::from_bytes(&[3; 32]);
    let key = hex::encode(signer.verifying_key().to_bytes());
    let signature = hex::encode(signer.sign(&bytes).to_bytes());
    Ok(verify_component_package(
        &bytes,
        &sha256_hex(&bytes),
        &key,
        &signature,
    ))
}

fn with(extra: &str) -> String {
    format!("{BASE}{extra}")
}

#[test]
fn every_section_the_sdk_writes_is_read() -> Result<(), Box<dyn Error>> {
    let admitted = admit(&with(WRITTEN_BY_THE_SDK))??;
    let manifest = admitted.manifest();

    assert_eq!(manifest.capabilities.http, ["api.example.org"]);
    assert_eq!(manifest.subscriptions[0].name, "person.removed");
    assert_eq!(manifest.jobs.len(), 3);
    assert_eq!(manifest.jobs[1].every.as_deref(), Some("15m"));
    assert_eq!(manifest.peers.optional, ["contacts"]);
    assert_eq!(manifest.secrets["api_key"], "Key of the service");
    assert_eq!(
        manifest.notifications["assigned"]["de"],
        "{title} gehört dir"
    );
    assert_eq!(manifest.listing.screenshots[0].file(), "assets/board.png");
    Ok(())
}

#[test]
fn unknown_sections_and_keys_are_refused() -> Result<(), Box<dyn Error>> {
    for extra in [
        "[webhooks]\nurl = \"x\"\n",
        "surprise = true\n",
        "[capabilities]\nshell = true\n",
        "[[subscriptions]]\nsource = \"a\"\nname = \"b\"\nfilter = \"c\"\n",
        "[[jobs]]\nname = \"a\"\ncron = \"* * * * *\"\n",
        "[peers]\nrequired = [\"a\"]\n",
        "[database]\nfloor = 1\n",
    ] {
        assert!(
            matches!(admit(&with(extra))?, Err(PluginError::InvalidManifest(_))),
            "{extra}"
        );
    }
    Ok(())
}

#[test]
fn unsound_sections_are_refused() -> Result<(), Box<dyn Error>> {
    for extra in [
        "[capabilities]\nhttp = [\"https://example.org\"]\n",
        "[capabilities]\nhttp = [\"localhost\"]\n",
        "[[subscriptions]]\nsource = \"A B\"\nname = \"b\"\n",
        "[[subscriptions]]\nsource = \"a\"\nname = \"\"\n",
        "[[jobs]]\nname = \"a\"\nevery = \"0m\"\n",
        "[[jobs]]\nname = \"a\"\nevery = \"soon\"\n",
        "[[jobs]]\nname = \"a\"\ndaily = \"24:00\"\n",
        "[[jobs]]\nname = \"a\"\nevery = \"1h\"\ndaily = \"03:00\"\n",
        "[[jobs]]\nname = \"a\"\n[[jobs]]\nname = \"a\"\n",
        "[peers]\noptional = [\"projects\"]\n",
        "[peers]\nlistens = [\"projects\"]\n",
        "[[subscriptions]]\nsource = \"contacts\"\nname = \"b\"\n",
        "[[events]]\nname = \"a\"\nsubject = \"item\"\ntext = \" \"\n",
        "[[events]]\nname = \"a\"\nsubject = \"item\"\ntext = \"A.\"\n\
         [[events]]\nname = \"a\"\nsubject = \"item\"\ntext = \"B.\"\n",
        "[secrets]\ntoken = \" \"\n",
        "[signing.\"Only a colour\"]\nwhy = { en = \"Signs\" }\n",
        "[signing.key]\nwhy = { de = \"Signiert\" }\n",
        "[signing.key]\nwhy = { en = \" \" }\n",
        "[notifications.done]\nde = \"Fertig\"\n",
        "[notifications.done]\nen = \"{title} is done\"\nde = \"Fertig\"\n",
    ] {
        assert!(
            matches!(admit(&with(extra))?, Err(PluginError::InvalidManifest(_))),
            "{extra}"
        );
    }
    Ok(())
}

#[test]
fn the_platform_is_nobodys_id() -> Result<(), Box<dyn Error>> {
    let manifest = BASE.replace("id = \"projects\"", "id = \"platform\"");

    assert!(matches!(
        admit(&manifest)?,
        Err(PluginError::InvalidManifest(_))
    ));
    Ok(())
}

#[test]
fn what_the_sdk_builds_is_admitted() -> Result<(), Box<dyn Error>> {
    let publisher = admit(PUBLISHER)??;
    let listener = admit(LISTENER)??;

    let event = &publisher.manifest().events[0];
    assert_eq!(event.name, "item-changed");
    assert_eq!(event.subject, "item");
    assert_eq!(event.text, "A work item was created or changed.");
    assert_eq!(listener.manifest().peers.listens, ["projects"]);
    assert_eq!(listener.manifest().subscriptions.len(), 3);
    Ok(())
}
