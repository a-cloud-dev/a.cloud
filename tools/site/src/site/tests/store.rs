use serde_json::json;

use super::stand::{Small, index, listed, served};

#[test]
fn new_apps_newer_versions_and_withdrawn_apps_come_from_the_list_alone() {
    let small = Small::new();
    let mut list = index(vec![
        listed("notes", "Notes", "1.9.0"),
        listed("notes", "Notes", "1.10.0"),
        listed("notes", "Notes", "1.11.0"),
        listed("boats", "Boats", "0.1.0"),
        listed("gone", "Gone", "1.0.0"),
    ]);
    list["highlighted"] = json!("boats");
    list["withdrawn"] = json!([
        { "id": "gone", "versions": "all", "action": "stop" },
        { "id": "notes", "versions": ["1.11.0"], "action": "warn" },
    ]);
    small.sign(list);

    let said = small.build().unwrap();

    assert!(
        small
            .page("apps/notes/index.html")
            .contains("data-version=\"1.10.0\"")
    );
    let store = small.page("apps/index.html");
    assert!(store.contains("data-highlight data-app=\"boats\""));
    for page in [
        "index.html",
        "apps/index.html",
        "search.json",
        "sitemap.xml",
        "apps.json",
    ] {
        let page = small.page(page);
        assert!(page.contains("boats") && !page.contains("gone"));
    }
    assert!(said.contains("README.md of a.cloud does not name: Boats"));
    assert!(said.contains("README.md of plugins was not looked at"));
    assert!(said.contains("profile/README.md of organisation was not looked at"));
}

#[test]
fn readmes_of_other_repositories_are_read_when_their_folders_are_given() {
    let small = Small::new();
    small.write("plugins/README.md", "Notes");
    small.write("organisation/profile/README.md", "Nothing");

    let said = small.build_with(&["sdk", "registry", "plugins", "organisation"], true);

    let said = said.unwrap();
    assert!(said.contains("profile/README.md of organisation does not name: Notes"));
    assert!(!said.contains("of plugins") && !said.contains("of a.cloud does not"));
}

#[test]
fn text_of_the_list_is_only_ever_text() {
    let small = Small::new();
    let hostile = "</template><script>alert(1)</script>\" onload=\"x";
    let mut entry = listed("notes", "Notes", "1.0.0");
    for field in ["names", "summaries", "descriptions"] {
        entry[field] = json!({ "en": hostile });
    }
    entry["category"] = json!("new-kind");
    entry["scopes"] = json!(["<script>"]);
    entry["downloadUrl"] = json!("javascript:alert(1)");
    small.sign(index(vec![entry]));

    small.build().unwrap();

    for page in ["index.html", "apps/index.html", "apps/notes/index.html"] {
        let page = small.page(page);
        assert!(
            !page.contains("<script>")
                && !page.contains("\" onload")
                && !page.contains("javascript:")
        );
    }
}

#[test]
fn what_an_app_serves_signs_and_reads_is_said_in_the_words_of_the_store() {
    let small = Small::new();
    let plain = small.build().map(|_| small.page("apps/notes/index.html"));
    let mut entry = listed("notes", "Notes", "1.0.0");
    entry["serves"] = json!([{ "path": "/caldav", "name": { "en": "Calendars" } }]);
    entry["signing"] = json!({
        "pass": { "kind": "rsa-sha256", "why": { "en": "Signs passes" } },
        "push": { "why": { "en": "Sends news" } },
    });
    entry["readsAll"] = json!([{ "kinds": ["text/calendar"], "why": { "en": "Finds <b>dates" } }]);
    small.sign(index(vec![entry]));

    small.build().unwrap();

    let (plain, page) = (plain.unwrap(), small.page("apps/notes/index.html"));
    for (capability, resource, why) in [
        ("serve", "/caldav", None),
        ("own-signing", "pass", Some("Signs passes")),
        ("signing", "push", Some("Sends news")),
        ("read-all", "text/calendar", Some("Finds &lt;b&gt;dates")),
    ] {
        let said = acloud_rights::capability_sentence(capability, Some(resource), "en");
        let title = said.title.replace('"', "&quot;");
        let reason = why.map(|why| format!("{}. The app says: {why}.", said.hint));
        for part in [title, reason.unwrap_or(said.hint)] {
            assert!(page.contains(&part), "{part}");
            assert!(!plain.contains(&part), "{part}");
        }
    }
}

#[test]
fn an_address_outside_the_registry_stops_the_build() {
    for address in [
        "https://evil.example/x.webp",
        "//evil.example/x.webp",
        "../../notes/1.0.0/assets/week.webp",
        "assets/week.webp?x",
        "assets/unsigned.webp",
    ] {
        let small = Small::new();
        let mut entry = listed("notes", "Notes", "1.0.0");
        entry["screenshots"][0]["file"] = json!(address);
        small.sign(index(vec![entry]));

        let cause = small.build().unwrap_err();

        assert!(cause.contains(address), "{address}: {cause}");
    }
    for (id, version) in [("../x", "1.0.0"), ("notes", "1.0"), ("notes", "../1")] {
        let small = Small::new();
        let list = index(vec![listed("notes", "Notes", "1.0.0")]).to_string();
        let list = list.replace("\"id\":\"notes\"", &format!("\"id\":\"{id}\""));
        let list = list.replace(
            "\"version\":\"1.0.0\"",
            &format!("\"version\":\"{version}\""),
        );
        small.sign(serde_json::from_str(&list).unwrap());

        assert!(small.build().unwrap_err().contains("is no app"));
    }
}

#[test]
fn the_newest_list_is_fetched_and_kept_for_a_build_without_a_connection() {
    let small = Small::new();
    let address = served(small.root().to_path_buf());
    small.change(
        "site/site.toml",
        "https://registry.example.org/main",
        &format!("{address}/registry"),
    );
    small.change(
        "site/sources.toml",
        "https://example.org/core",
        &format!("{address}/core"),
    );

    small.build_with(&["sdk"], false).unwrap();

    assert!(small.page("index.html").contains("--branch v2.5.0"));
    assert!(small.page("apps/index.html").contains("Notes"));
    std::fs::rename(small.root().join("registry"), small.root().join("away")).unwrap();
    assert!(small.build_with(&["sdk"], true).is_ok());
    let cause = small.build_with(&["sdk"], false).unwrap_err();
    assert!(
        cause.contains("/registry/") && cause.contains("--offline"),
        "{cause}"
    );
}

#[test]
fn a_changed_list_never_replaces_the_kept_one() {
    let small = Small::new();
    let address = served(small.root().to_path_buf());
    small.change(
        "site/site.toml",
        "https://registry.example.org/main",
        &format!("{address}/registry"),
    );
    small.change(
        "site/sources.toml",
        "https://example.org/core",
        &format!("{address}/core"),
    );
    small.build_with(&["sdk"], false).unwrap();
    small.change("registry/index.json", "Notes", "Nodes");

    assert!(
        small
            .build_with(&["sdk"], false)
            .unwrap_err()
            .contains("signature")
    );

    assert!(small.build_with(&["sdk"], true).is_ok());
}

#[test]
fn an_empty_list_leaves_a_site_without_apps() {
    let small = Small::new();
    small.sign(index(Vec::new()));

    let said = small.build().unwrap();

    assert!(said.contains("docs/use/one/ is about notes, which is not in the store"));
    assert!(
        !small
            .page("apps/index.html")
            .contains("class=\"highlight\"")
    );
}
