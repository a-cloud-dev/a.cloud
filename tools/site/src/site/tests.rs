use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::build;

const LISTING: &str = r#"
category = "productivity"
icon = "assets/icon.svg"
names = { en = "Notes" }
summaries = { en = "Write <it> down." }
descriptions = { en = "Notes for everybody." }
[[screenshots]]
file = "assets/page.webp"
alt = { en = "A page" }
[[changelog]]
version = "next"
date = "2026-12-20"
entries = { en = ["Not out yet"] }
[[changelog]]
version = "1.0.0"
date = "2026-12-01"
entries = { en = ["The first one"] }
"#;
const BUILT: &str = r#"
[notes]
version = "1.0.0"
scopes = ["acloud:platform/sql"]
ports = []
works_with = []
"#;
const SITE: &str = r#"
base = "/a.cloud/"
address = "https://example.org"
language = "en"
is_store_open = false
highlight = "notes"
allowed_example = "notes"
[[strip]]
app = "notes"
picture = "page.webp"
says = "Write."
"#;
const SOURCES: &str = r#"
core = { repository = "https://example.org/core" }
sdk = { repository = "https://example.org/sdk" }
plugins = { repository = "https://example.org/plugins" }
"#;
const MENU: &str = r#"
left_out = { "core:docs/README.md" = "an index" }
[[part]]
id = "use"
title = "Use"
sign = "compass"
summary = "For everybody."
[[part.group]]
title = "Begin"
page = [
  { path = "one", from = "core:docs/one.md" },
  { path = "two", from = "sdk:guide/two.md", starts = ["Two", "Three"] },
  { path = "four", from = "sdk:guide/two.md", starts = ["Four"] },
]
[[part]]
id = "build"
title = "Build an app"
sign = "wrench"
summary = "For authors."
[[part.group]]
title = "Begin"
page = [{ path = "first-app", from = "sdk:guide/first.md" }]
[[part]]
id = "run"
title = "Run"
sign = "server"
summary = "For administrators."
[[part.group]]
title = "Begin"
page = [{ path = "install", from = "core:docs/install.md" }]
"#;

struct Small(tempfile::TempDir);

impl Small {
    fn new() -> Self {
        let small = Self(tempfile::tempdir().unwrap());
        let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site");
        for folder in ["assets", "signs", "templates", "words"] {
            copy(&own.join(folder), &small.root().join("site").join(folder));
        }
        let picture = own.join("pictures/kit/rows.webp");
        let app = "plugins/plugins/notes";
        small.write("site/rights.toml", &text(&own.join("rights.toml")));
        for (file, said) in [
            ("Cargo.toml", "[workspace.package]\nversion = \"9.8.7\"\n"),
            ("site/site.toml", SITE),
            ("site/sources.toml", SOURCES),
            ("site/menu.toml", MENU),
            ("site/built.toml", BUILT),
            ("docs/README.md", "# Index\n"),
            ("docs/install.md", "# Install\n\nIt.\n"),
            (
                "docs/one.md",
                "---\napp: notes\n---\n# One\n\n[Four](one.md#later) ![A page](page.webp)\n\n## Later\n",
            ),
            ("sdk/guide/first.md", "# First\n\n[Four](two.md#four)\n"),
            (
                "sdk/guide/two.md",
                "# Two\n\n## Three\n\n`x`\n\n## Four\n\nEnd.\n",
            ),
            (&format!("{app}/listing.toml"), LISTING),
            (&format!("{app}/plugin.toml"), ""),
            (
                &format!("{app}/Cargo.toml"),
                "[package]\nversion = \"1.0.0\"\n",
            ),
            (
                &format!("{app}/assets/icon.svg"),
                "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
            ),
        ] {
            small.write(file, said);
        }
        std::fs::copy(&picture, small.root().join("docs/page.webp")).unwrap();
        let shot = small.root().join(app).join("assets/page.webp");
        std::fs::copy(&picture, shot).unwrap();
        small
    }

    fn root(&self) -> &Path {
        self.0.path()
    }

    fn write(&self, file: &str, said: &str) {
        let to = self.root().join(file);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, said).unwrap();
    }

    fn change(&self, file: &str, from: &str, to: &str) {
        let said = text(&self.root().join(file));
        assert!(said.contains(from));
        self.write(file, &said.replace(from, to));
    }

    fn build(&self) -> Result<(), String> {
        let instead = ["sdk", "plugins"].map(|name| (name.to_owned(), self.root().join(name)));
        let instead: BTreeMap<String, PathBuf> = instead.into_iter().collect();
        let built = build(self.root(), &instead);
        built.map(|_| ()).map_err(|cause| cause.to_string())
    }

    fn page(&self, path: &str) -> String {
        text(&self.root().join("target/site/a.cloud").join(path))
    }
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &to);
        } else {
            std::fs::copy(entry.path(), to).unwrap();
        }
    }
}

#[test]
fn a_small_site_is_built_from_the_texts_and_the_apps() {
    let small = Small::new();

    assert_eq!(small.build(), Ok(()));

    assert!(small.page("index.html").contains("--branch v9.8.7"));
    let first = small.page("docs/build/first-app/index.html");
    assert!(first.contains("href=\"/a.cloud/docs/use/four/\""));
    let one = small.page("docs/use/one/index.html");
    assert!(one.contains("href=\"/a.cloud/apps/notes/\"") && one.contains("alt=\"A page\""));
    let two = small.page("docs/use/two/index.html");
    assert!(two.contains("id=\"three\"") && !two.contains("End."));
    let app = small.page("apps/notes/index.html");
    assert!(app.contains("Write &lt;it&gt; down."));
    assert!(app.contains("Your data in this app") && app.contains("Not out yet"));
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
        (
            "docs/one.md",
            "app: notes",
            "app: gone",
            "no app with the name",
        ),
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
        ("site/built.toml", "1.0.0", "0.9.0", "notes"),
        (
            "site/site.toml",
            "highlight = \"notes\"",
            "highlight = \"x\"",
            "x",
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
fn an_open_store_shows_the_way_to_install() {
    let small = Small::new();
    small.change(
        "site/site.toml",
        "is_store_open = false",
        "is_store_open = true",
    );

    assert_eq!(small.build(), Ok(()));

    let app = small.page("apps/notes/index.html");
    assert!(app.contains("How to install") && !app.contains("being prepared"));
    assert!(app.contains("The first one") && !app.contains("Not out yet"));
}
