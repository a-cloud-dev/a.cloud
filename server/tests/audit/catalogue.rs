use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use acloud_api::{ROUTES, Trail};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn listed() -> BTreeSet<String> {
    let text =
        std::fs::read_to_string(root().join("server/resources/js/features/audit/actions.ts"))
            .expect("actions.ts");
    let list = text.split("] as const").next().expect("list");
    list.split('\'')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn sources(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).expect("directory").flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() && !matches!(name.as_str(), "tests" | "target" | "node_modules" | "fuzz") {
            sources(&path, found);
        } else if name.ends_with(".rs") {
            found.push(path);
        }
    }
}

const MANAGING: [(&str, &[&str]); 3] = [
    (
        "crates/apps/src",
        &["admin.", "component.", "manager.", "pool.", "registry."],
    ),
    ("crates/platform/src/secrets/guesses.rs", &["component."]),
    (
        "crates/people/src",
        &["admin.", "auth.", "iam.rule.", "manager.", "person."],
    ),
];

fn is_action(text: &str) -> bool {
    text.contains('.')
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c == '.' || c == '_')
}

fn literals(text: &str, families: &[&str]) -> Vec<String> {
    let all = text.split('"').skip(1).step_by(2);
    let actions = all.filter(|text| is_action(text));
    let of_a_family = |text: &&str| families.iter().any(|family| text.starts_with(family));
    actions.filter(of_a_family).map(str::to_owned).collect()
}

fn literal_after(text: &str, marker: &str) -> Vec<String> {
    text.match_indices(marker)
        .filter_map(|(at, _)| {
            let rest = &text[at + marker.len()..];
            let end = rest.find('"')?;
            let action = &rest[..end];
            is_action(action).then(|| action.to_owned())
        })
        .collect()
}

#[test]
fn every_action_the_server_records_has_a_sentence_in_the_audit_page() {
    let known = listed();
    let mut recorded: BTreeSet<String> = ROUTES
        .iter()
        .filter_map(|route| match route.trail? {
            Trail::ByRoute { action, .. }
            | Trail::ByCore { action, .. }
            | Trail::ByHandler { action } => Some(action.to_owned()),
            Trail::Nothing { .. } => None,
        })
        .collect();
    let mut files = Vec::new();
    for directory in ["crates/core/src", "crates/mcp/src", "server/src"] {
        sources(&root().join(directory), &mut files);
    }
    for file in files {
        let text = std::fs::read_to_string(&file).expect("source");
        for marker in [
            "action: \"",
            "audit_session(&session, \"",
            ".record(actor, \"",
            "audit::record(\n        &cloud,\n        &Arrival::of(&request),\n        Actor::known(account.user.id, &account.user.username),\n        \"",
        ] {
            recorded.extend(literal_after(&text, marker));
        }
    }
    for (directory, families) in MANAGING {
        let mut files = Vec::new();
        let place = root().join(directory);
        if place.is_file() {
            files.push(place);
        } else {
            sources(&place, &mut files);
        }
        for file in files {
            let text = std::fs::read_to_string(&file).expect("source");
            recorded.extend(literals(&text, families));
        }
    }
    for one in [
        "component.distrust",
        "component.secret.guessed",
        "manager.key.revoke",
        "admin.group.create",
    ] {
        assert!(recorded.contains(one), "{one} is recorded but not found");
    }
    let missing: Vec<&String> = recorded
        .iter()
        .filter(|action| !known.contains(*action))
        .collect();

    assert!(
        missing.is_empty(),
        "add a label and a sentence for {missing:?} in features/audit/actions.ts and i18n/*/audit.ts"
    );
}
