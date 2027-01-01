use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::super::build;

pub const KEY: [u8; 32] = [7; 32];
pub const WEEK: &str = "assets/week.webp";

pub const SITE: &str = r#"
base = "/a.cloud/"
address = "https://example.org"
language = "en"
registry = "https://registry.example.org/main/"
registry_key = "KEY"
categories_from = 1
[[day]]
id = "write"
title = "Write"
says = "Lists."
alt = "A list"
beside = "One line"
taken = { app = "notes", version = "0.9.0" }
[[evening]]
id = "rights"
icon = "rights"
title = "Look"
says = "Before."
alt = "Rights"
taken = { app = "notes", version = "1.0.0" }
[[evening]]
id = "later"
title = "Not yet"
says = "Comes."
alt = "Later"
taken = { app = "notes", version = "1.0.1" }
"#;
pub const SOURCES: &str = r#"
core = { repository = "https://example.org/core" }
sdk = { repository = "https://example.org/sdk" }
"#;
pub const MENU: &str = r#"
left_out = { "core:docs/README.md" = "an index" }
[[part]]
id = "use"
title = "Use"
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
summary = "For authors."
[[part.group]]
title = "Begin"
page = [{ path = "first-app", from = "sdk:guide/first.md" }]
[[part]]
id = "run"
title = "Run"
summary = "For administrators."
[[part.group]]
title = "Begin"
page = [{ path = "install", from = "core:docs/install.md" }]
"#;

pub fn listed(id: &str, name: &str, version: &str) -> Value {
    json!({
        "id": id,
        "version": version,
        "category": "productivity",
        "names": { "en": name },
        "summaries": { "en": "Write <it> down." },
        "descriptions": { "en": format!("{name} for everybody.\n\n- <b onclick=x>bold</b>") },
        "icon": "assets/icon.svg",
        "screenshots": [{ "file": WEEK, "alt": { "en": "A \"page\"" } }],
        "changelog": [
            { "version": "next", "date": "2026-12-20", "entries": { "en": ["Not out yet"] } },
            { "version": version, "date": "2026-12-01", "entries": { "en": ["The first one"] } },
        ],
        "scopes": ["acloud:platform/sql", "acloud:platform/log"],
        "downloadUrl": format!("https://github.com/o/plugins/releases/download/{id}-v{version}/x.acpkg"),
    })
}

pub fn index(packages: Vec<Value>) -> Value {
    json!({ "packages": packages, "generated_at": 5, "highlighted": null })
}

pub struct Small(tempfile::TempDir);

impl Small {
    pub fn new() -> Self {
        let small = Self(tempfile::tempdir().unwrap());
        let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site");
        for folder in ["assets", "signs", "templates", "words"] {
            copy(&own.join(folder), &small.root().join("site").join(folder));
        }
        let key = SigningKey::from_bytes(&KEY).verifying_key();
        let settings = SITE.replace("KEY", &hex::encode(key.as_bytes()));
        for (file, said) in [
            ("site/rights.toml", text(&own.join("rights.toml")).as_str()),
            ("site/site.toml", &settings),
            ("site/sources.toml", SOURCES),
            ("site/menu.toml", MENU),
            ("site/icons/rights.svg", "<svg/>"),
            ("Cargo.toml", "[workspace.package]\nversion = \"9.8.7\"\n"),
            ("README.md", "The app Notes."),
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
        ] {
            small.write(file, said);
        }
        small.draw("docs/page.webp");
        for name in [
            "write",
            "write-dark",
            "write-phone",
            "write-beside",
            "rights",
            "rights-phone",
            "later",
            "later-phone",
        ] {
            small.draw(&format!("site/pictures/start/{name}.webp"));
        }
        small.sign(index(vec![listed("notes", "Notes", "1.0.0")]));
        small
    }

    pub fn draw(&self, file: &str) -> String {
        let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/pictures/kit/rows.webp");
        self.write(file, "");
        let drawn = std::fs::read(own).unwrap();
        std::fs::write(self.root().join(file), &drawn).unwrap();
        hex::encode(Sha256::digest(&drawn))
    }

    pub fn sign(&self, mut index: Value) {
        for entry in index["packages"].as_array_mut().unwrap() {
            let (id, version) = (
                entry["id"].as_str().unwrap(),
                entry["version"].as_str().unwrap(),
            );
            let folder = format!("registry/{id}/{version}");
            self.write(&format!("{folder}/assets/icon.svg"), "<svg/>");
            let drawn = self.draw(&format!("{folder}/{WEEK}"));
            entry["artwork"] = json!([
                { "path": "assets/icon.svg", "sha256": hex::encode(Sha256::digest("<svg/>")) },
                { "path": WEEK, "sha256": drawn },
            ]);
        }
        let list = index.to_string();
        let signature = SigningKey::from_bytes(&KEY).sign(list.as_bytes());
        self.write("registry/index.json", &list);
        self.write(
            "registry/index.json.sig",
            &hex::encode(signature.to_bytes()),
        );
    }

    pub fn root(&self) -> &Path {
        self.0.path()
    }

    pub fn write(&self, file: &str, said: &str) {
        let to = self.root().join(file);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, said).unwrap();
    }

    pub fn change(&self, file: &str, from: &str, to: &str) {
        let said = text(&self.root().join(file));
        assert!(said.contains(from));
        self.write(file, &said.replace(from, to));
    }

    pub fn build(&self) -> Result<String, String> {
        self.build_with(&["sdk", "registry"], true)
    }

    pub fn build_with(&self, given: &[&str], is_offline: bool) -> Result<String, String> {
        let folder = |name: &&str| ((*name).to_owned(), self.root().join(name));
        let given: BTreeMap<String, PathBuf> = given.iter().map(folder).collect();
        build(self.root(), &given, is_offline).map_err(|cause| cause.to_string())
    }

    pub fn page(&self, path: &str) -> String {
        text(&self.root().join("target/site/a.cloud").join(path))
    }
}

pub fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

pub fn copy(from: &Path, to: &Path) {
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

pub fn served(folder: PathBuf) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let own = address.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut asked = [0; 2048];
            let size = stream.read(&mut asked).unwrap();
            let asked = String::from_utf8_lossy(&asked[..size]).into_owned();
            let path = asked.split(' ').nth(1).unwrap().trim_start_matches('/');
            let found = std::fs::read(folder.join(path));
            let (head, body) = match found {
                _ if path == "core/releases/latest" => {
                    let to = format!("302 Found\r\nLocation: {own}/core/releases/tag/v2.5.0");
                    (to, Vec::new())
                }
                Ok(body) => ("200 OK".to_owned(), body),
                Err(_) => ("404 Not Found".to_owned(), Vec::new()),
            };
            let size = body.len();
            let head =
                format!("HTTP/1.1 {head}\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n");
            let _ = stream.write_all(&[head.into_bytes(), body].concat());
        }
    });
    address
}
