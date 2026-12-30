use super::PluginManifest;

fn manifest(actions: &str) -> String {
    format!(
        "id = 'forms'\nname = 'Forms'\nversion = '2.0.0'\nruntime = 'component'\nentry = 'component.wasm'\n[contributes]\ncomponent_actions = {actions}\n"
    )
}

#[test]
fn only_a_declared_action_resolves_to_fixed_ingress() -> Result<(), Box<dyn std::error::Error>> {
    let declared = PluginManifest::parse_component_toml(&manifest("['refresh', 'submit-form']"))?;
    let snapshot = serde_json::from_value::<PluginManifest>(serde_json::to_value(declared)?)?;
    assert_eq!(
        snapshot.component_action_path("submit-form").as_deref(),
        Some("/actions/submit-form")
    );
    for action in [
        "missing",
        "../submit-form",
        "/submit-form",
        "submit-form?x=y",
        "SUBMIT-FORM",
    ] {
        assert_eq!(snapshot.component_action_path(action), None);
    }
    Ok(())
}

#[test]
fn invalid_component_action_declarations_are_rejected() {
    for actions in [
        "['refresh', 'refresh']",
        "['../refresh']",
        "['']",
        "['refresh?x=y']",
    ] {
        assert!(PluginManifest::parse_component_toml(&manifest(actions)).is_err());
    }
    let over_limit = (0..65)
        .map(|id| format!("'action-{id}'"))
        .collect::<Vec<_>>()
        .join(", ");
    assert!(PluginManifest::parse_component_toml(&manifest(&format!("[{over_limit}]"))).is_err());
}

#[test]
fn a_version_has_three_numbers() {
    for version in ["1.0", "v1.0.0", "2026-12-30", "1.0.0.1", "latest"] {
        let raw = manifest("[]").replace("'2.0.0'", &format!("'{version}'"));
        let refused = PluginManifest::parse_component_toml(&raw)
            .err()
            .map(|error| error.to_string());
        assert!(
            refused.is_some_and(|said| said.contains("like 1.2.0")),
            "{version}"
        );
    }
    for version in ["0.1.0", "1.2.0-rc.1", "1.2.0+build.7"] {
        let raw = manifest("[]").replace("'2.0.0'", &format!("'{version}'"));
        assert!(
            PluginManifest::parse_component_toml(&raw).is_ok(),
            "{version}"
        );
    }
}

#[test]
fn a_package_in_the_old_format_is_refused_by_name() {
    for runtime in ["wasm", "http", "builtin"] {
        let raw = manifest("[]").replace("'component'", &format!("'{runtime}'"));
        let refused = PluginManifest::parse_component_toml(&raw);
        assert!(
            refused.is_err_and(|error| error.to_string().contains("old plugin format")),
            "{runtime}"
        );
    }
}

fn named(id: &str) -> crate::Result<PluginManifest> {
    PluginManifest::parse_component_toml(&manifest("[]").replace("'forms'", &format!("'{id}'")))
}

#[test]
fn an_id_that_a_cloud_uses_itself_is_refused_in_plain_words() {
    for id in [
        "platform", "acloud", "core", "system", "files", "people", "ai", "admin", "account", "home",
    ] {
        let refused = named(id).err().map(|error| error.to_string());

        assert!(
            refused.as_ref().is_some_and(|said| said.contains(&format!(
                "the id `{id}` belongs to a.cloud itself: choose another one"
            ))),
            "{id}: {refused:?}"
        );
    }
    assert!(named("files-archive").is_ok());
}

#[test]
fn the_id_of_every_built_in_app_is_reserved() {
    for id in acloud_rights::zones::SUITE_APPS {
        assert!(named(id).is_err(), "{id}");
    }
}
