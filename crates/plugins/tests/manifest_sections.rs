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
[[ports]]
name = "talk"
port = 7400
encryption = "later"
[[workers]]
name = "delivery"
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
const HERALD: &str = include_str!("fixtures/sdk-herald/manifest.toml");
const COUNT_NEWS: &[u8] = include_bytes!("fixtures/sdk-herald/count_news.json");
const EVENT_LIST: &[u8] = include_bytes!("fixtures/sdk-c01af24/events.toml");

type Admitted = Result<Result<ComponentAdmission, PluginError>, Box<dyn Error>>;

fn admit(manifest: &str) -> Admitted {
    admit_with(manifest, ("events.toml", EVENT_LIST))
}

fn admit_with(manifest: &str, file: (&str, &[u8])) -> Admitted {
    let component = wat::parse_str("(component)")?;
    let bytes = build_acpkg(manifest, &[("component.wasm", &component), file])?;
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
    assert_eq!(
        (manifest.ports[0].name.as_str(), manifest.ports[0].port),
        ("talk", 7400)
    );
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
fn servers_an_app_connects_to_are_read() -> Result<(), Box<dyn Error>> {
    let admitted = admit(&with(
        "[lookups]\nwhy = { en = \"Finds servers\" }\n\
         [connects.delivery]\nports = [25]\nhosts = \"any\"\nwhy = { en = \"Sends\" }\n\
         [connects.relay]\nports = [465, 587]\nhosts = [\"*.example.org\"]\nwhy = { en = \"Sends\" }\n",
    ))??;
    let written = serde_json::to_value(admitted.manifest())?;

    assert_eq!(written["connects"]["delivery"]["hosts"], "any");
    assert_eq!(written["connects"]["relay"]["hosts"][0], "*.example.org");
    assert!(written["lookups"].is_object());
    Ok(())
}

#[test]
fn a_key_the_server_makes_is_told_apart_from_a_typed_one() -> Result<(), Box<dyn Error>> {
    let admitted = admit(&with(
        "[signing.mail]\nkind = \"rsa-sha256\"\nwhy = { en = \"Signs mail\" }\n\
         [signing.ticket]\nwhy = { en = \"Signs tickets\" }\n",
    ))??;
    let written = serde_json::to_value(admitted.manifest())?;

    assert_eq!(written["signing"]["mail"]["kind"], "rsa-sha256");
    assert!(written["signing"]["ticket"].get("kind").is_none());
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
        "[[workers]]\nname = \"A B\"\n",
        "[[workers]]\nname = \"a\"\n[[workers]]\nname = \"a\"\n",
        "[[ports]]\nname = \"Talk\"\nport = 7400\nencryption = \"none\"\n",
        "[[ports]]\nname = \"talk\"\nport = 0\nencryption = \"none\"\n",
        "[[ports]]\nname = \"talk\"\nport = 22\nencryption = \"none\"\n",
        "[[ports]]\nname = \"talk\"\nport = 80\nencryption = \"later\"\n",
        "[[ports]]\nname = \"talk\"\nport = 443\nencryption = \"always\"\n",
        "[[ports]]\nname = \"talk\"\nport = 5432\nencryption = \"none\"\n",
        "[[ports]]\nname = \"talk\"\nport = 7400\n",
        "[[ports]]\nname = \"a\"\nport = 7400\nencryption = \"none\"\n\
         [[ports]]\nname = \"b\"\nport = 7400\nencryption = \"always\"\n",
        "[[ports]]\nname = \"a\"\nport = 7400\nencryption = \"none\"\n\
         [[ports]]\nname = \"a\"\nport = 7401\nencryption = \"none\"\n",
        "[lookups]\nwhy = { de = \"Sucht\" }\n",
        "[connects.out]\nports = []\nhosts = \"any\"\nwhy = { en = \"Sends\" }\n",
        "[connects.out]\nports = [0]\nhosts = \"any\"\nwhy = { en = \"Sends\" }\n",
        "[connects.out]\nports = [25, 25]\nhosts = \"any\"\nwhy = { en = \"Sends\" }\n",
        "[connects.out]\nports = [25]\nhosts = \"all\"\nwhy = { en = \"Sends\" }\n",
        "[connects.out]\nports = [25]\nhosts = []\nwhy = { en = \"Sends\" }\n",
        "[connects.out]\nports = [25]\nhosts = [\"*\"]\nwhy = { en = \"Sends\" }\n",
        "[connects.out]\nports = [25]\nhosts = [\"a.*.org\"]\nwhy = { en = \"Sends\" }\n",
        "[connects.out]\nports = [25]\nhosts = \"any\"\n",
        "[peers]\noptional = [\"projects\"]\n",
        "[peers]\nlistens = [\"projects\"]\n",
        "[[subscriptions]]\nsource = \"contacts\"\nname = \"b\"\n",
        "[[events]]\nname = \"a\"\nsubject = \"item\"\ntext = { en = \" \" }\n",
        "[[events]]\nname = \"a\"\nsubject = \"item\"\ntext = { en = \"A.\" }\n\
         [[events]]\nname = \"a\"\nsubject = \"item\"\ntext = { en = \"B.\" }\n",
        "[secrets]\ntoken = \" \"\n",
        "[signing.\"Only a colour\"]\nwhy = { en = \"Signs\" }\n",
        "[signing.key]\nwhy = { de = \"Signiert\" }\n",
        "[signing.key]\nwhy = { en = \" \" }\n",
        "[signing.key]\nkind = \"ed25519\"\nwhy = { en = \"Signs\" }\n",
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

const FIELD: &str = r#"
[[provides]]
interface = "acme:stock/goods"
reads = ["list", "find"]
changes = ["take"]
personal = true
title = { en = "Read and change the stock", de = "Den Bestand lesen und ändern" }
text = { en = "Sees all goods and can take some out", de = "Sieht alle Waren und kann welche entnehmen" }
[[events]]
interface = "acme:stock/goods"
name = "goods.taken"
subject = "good"
text = { en = "Learn when goods are taken", de = "Erfahren, wenn Waren entnommen werden" }
[[subscriptions]]
source = "acme:orders/book"
name = "order.placed"
[peers]
optional = ["acme:orders/book"]
"#;

#[test]
fn a_field_of_its_own_is_declared_in_the_manifest() -> Result<(), Box<dyn Error>> {
    let admitted = admit(&with(FIELD))??;
    let manifest = admitted.manifest();

    let goods = manifest.provided("acme:stock/goods@1.2.0");
    let goods = goods.ok_or("the interface is not listed")?;
    assert_eq!(goods.reads, ["list", "find"]);
    assert_eq!(goods.changes, ["take"]);
    assert!(goods.personal);
    assert_eq!(goods.title["de"], "Den Bestand lesen und ändern");
    assert_eq!(
        manifest.events[0].interface.as_deref(),
        Some("acme:stock/goods")
    );
    assert_eq!(manifest.subscriptions[0].source, "acme:orders/book");
    Ok(())
}

#[test]
fn an_unsound_field_is_refused() -> Result<(), Box<dyn Error>> {
    let sound = with(FIELD);
    admit(&sound)??;
    for (part, instead) in [
        ("acme:stock/goods", "acme:stock/goods@1.0.0"),
        ("acme:stock/goods", "acloud:platform/mail"),
        ("acme:stock/goods", "stock"),
        ("changes = [\"take\"]", "changes = [\"list\"]"),
        ("changes = [\"take\"]", "changes = [\"Take It\"]"),
        ("changes = [\"take\"]", "writes = [\"take\"]"),
        ("title = { en =", "title = { fr ="),
        ("\nsubject = \"good\"", "\nsubject = \"\""),
        ("source = \"acme:orders/book\"", "source = \"acme:orders\""),
    ] {
        let changed = sound.replace(part, instead);
        assert_ne!(changed, sound);
        assert!(
            matches!(admit(&changed)?, Err(PluginError::InvalidManifest(_))),
            "{instead}"
        );
    }
    let foreign = sound.replacen(
        "interface = \"acme:stock/goods\"",
        "interface = \"acme:stock/other\"",
        1,
    );
    assert!(matches!(
        admit(&foreign)?,
        Err(PluginError::InvalidManifest(_))
    ));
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
    assert_eq!(event.text["en"], "A work item was created or changed.");
    assert_eq!(listener.manifest().peers.listens, ["projects"]);
    assert_eq!(listener.manifest().subscriptions.len(), 3);
    Ok(())
}

#[test]
fn every_text_the_sdk_packs_is_admitted_in_every_language() -> Result<(), Box<dyn Error>> {
    let admitted = admit_with(HERALD, ("tools/count_news.json", COUNT_NEWS))??;
    let manifest = admitted.manifest();

    let shown = [
        (&manifest.events[0].text, "Eine Nachricht wurde erzählt."),
        (&manifest.tools[0].about, "Zählt die Nachrichten."),
        (&manifest.serves[0].name, "Nachrichten für Programme"),
        (&manifest.servers["printer"].why, "Druckt die Nachrichten"),
        (&manifest.webhooks["wire"].title, "Von Nachrichten erfahren"),
        (&manifest.notifications["told"], "{title} wurde erzählt"),
        (
            &manifest.signing["pass"].why,
            "Unterschreibt die Ausweise von Lesern",
        ),
    ];
    for (texts, german) in shown {
        assert_eq!(texts["de"], german);
        assert!(texts.contains_key("en"));
    }
    Ok(())
}

const UNSEEN: &str = "[[resources]]\nkind = \"ledger\"\nactions = [\"open\", \"book\"]\n";

#[test]
fn a_kind_says_which_action_means_seeing_unless_it_has_view() -> Result<(), Box<dyn Error>> {
    let refused = admit(&with(UNSEEN))?.err().map(|error| error.to_string());
    let named = format!("{UNSEEN}to_see = \"open\"\n");
    let undeclared = format!("{UNSEEN}to_see = \"peek\"\n");

    let message = refused.ok_or("admitted without an action that means seeing")?;
    assert!(
        message.contains("`ledger`") && message.contains("to_see = "),
        "{message}"
    );
    assert!(admit(&with(&named))?.is_ok());
    assert!(admit(&with(&undeclared))?.is_err());
    Ok(())
}
