mod stand;
mod store;

use stand::Small;

#[test]
fn a_small_site_is_built_from_the_texts_and_the_apps() {
    let small = Small::new();

    small.build().unwrap();

    assert!(small.page("index.html").contains("--branch v9.8.7"));
    let first = small.page("docs/build/first-app/index.html");
    assert!(first.contains("href=\"/a.cloud/docs/use/four/\""));
    let one = small.page("docs/use/one/index.html");
    assert!(one.contains("href=\"/a.cloud/apps/notes/\"") && one.contains("alt=\"A page\""));
    let two = small.page("docs/use/two/index.html");
    assert!(two.contains("id=\"three\"") && !two.contains("End."));
    let app = small.page("apps/notes/index.html");
    assert!(app.contains("Write &lt;it&gt; down."));
    assert!(app.contains("<li>&lt;b onclick=x&gt;bold&lt;"));
    assert!(app.contains("Your data in this app") && !app.contains("Not out yet"));
    assert!(app.contains("Kept on your server, apart from other apps"));
    assert!(small.page("search.json").contains("Write <it> down."));
}

#[test]
fn whatever_a_reader_would_stumble_over_stops_the_build() {
    let wrong = [
        ("docs/one.md", "one.md#later", "gone.md", "leads nowhere"),
        (
            "docs/one.md",
            "#later",
            "#gone",
            "a heading that is not there",
        ),
        ("docs/one.md", "page.webp", "gone.webp", "gone.webp"),
        ("docs/one.md", "![A page]", "![]", "no text that says it"),
        (
            "docs/one.md",
            "app: notes",
            "app: notes\nmood: good",
            "mood",
        ),
        (
            "site/menu.toml",
            "\"core:docs/README.md\"",
            "\"x\"",
            "in no menu",
        ),
        ("site/menu.toml", "\"Two\", ", "", "exactly once"),
        ("docs/one.md", "[Four](one.md#later)", "<b>x</b>", "HTML"),
        ("registry/index.json", "Notes", "Nodes", "signature"),
        ("registry/index.json.sig", "0", "1", "signature"),
        (
            "registry/notes/1.0.0/assets/icon.svg",
            "<svg/>",
            "<svg />",
            "was signed",
        ),
    ];
    for (file, from, to, said) in wrong {
        let small = Small::new();
        small.change(file, from, to);

        let answer = small.build();

        let cause = answer.expect_err(&format!("{file} with {to} was taken"));
        assert!(cause.contains(said), "{file} with {to}: {cause}");
    }
}

#[test]
fn a_step_shows_its_picture_for_both_themes_and_sizes_and_waits_for_its_version() {
    let small = Small::new();

    let said = small.build().unwrap();

    let home = small.page("index.html");
    for file in [
        "write.webp",
        "write-dark.webp",
        "write-phone.webp",
        "write-beside.webp",
        "rights-phone.webp",
    ] {
        assert!(home.contains(&format!("/a.cloud/pictures/start/{file}")));
    }
    assert!(!home.contains("Not yet"));
    assert!(said.contains("\"write\" shows Notes 0.9.0, the store has 1.0.0"));
    assert!(said.contains("\"later\" is left out until the store has notes 1.0.1"));
    assert!(!said.contains("\"rights\""));
}

#[test]
fn few_apps_stand_together_without_categories() {
    let small = Small::new();
    small.change(
        "site/site.toml",
        "categories_from = 1",
        "categories_from = 2",
    );

    small.build().unwrap();

    assert!(!small.page("apps/index.html").contains("apps/category/"));
    assert!(
        !small
            .root()
            .join("target/site/a.cloud/apps/category")
            .exists()
    );
}
