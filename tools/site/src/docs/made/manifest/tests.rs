use super::*;

const CODE: &str = r#"//! What is approved.
#[derive(Deserialize)]
pub struct Declared {
    #[serde(default)]
    pub serves: Vec<Serve>,
    /// Names and labels.
    #[serde(default)]
    pub secrets: BTreeMap<String, String>,
    #[serde(default)]
    pub connects: BTreeMap<String, Connects>,
}
/// A path.
#[derive(Deserialize)]
pub struct Serve {
    pub path: String,
    /// Forwards.
    pub redirect: Option<String>,
    pub sign: Sign,
}
#[derive(Deserialize)]
pub struct Sign {
    pub kind: Kind,
}
#[derive(Deserialize)]
pub enum Kind {
    #[serde(rename = "rsa-sha256")]
    Rsa,
    Token,
}
#[derive(Deserialize)]
pub struct Connects {
    #[serde(default)]
    pub ports: Vec<u16>,
}
struct Unread {
    pub never: String,
}
"#;
const GUIDE_TEXT: &str =
    "# A\n\n```toml\n[[serves]]\npath = \"/a\"\n\n[secrets]\ntoken = \"Token\"\n```\n";

#[test]
fn every_section_is_told_from_the_structs_that_read_it() {
    let folder = tempfile::tempdir().unwrap();
    for (file, said) in [(FOLDER, "declared.rs"), (GUIDE, "a.md")] {
        let path = folder.path().join(file);
        std::fs::create_dir_all(&path).unwrap();
        let text = if said == "a.md" { GUIDE_TEXT } else { CODE };
        std::fs::write(path.join(said), text).unwrap();
    }

    let shown = text(folder.path()).unwrap();

    for expected in [
        "# plugin.toml\n\nWhat is approved.",
        "## `[[serves]]`\n\nA path.\n\n```toml\n[[serves]]\npath = \"/a\"\n```",
        "| `path` | text, needed |  |",
        "| `redirect` | text | Forwards. |",
        "| `sign.kind` | `rsa-sha256` or `Token`, needed |  |",
        "## `[secrets]`\n\nNames and labels.",
        "## `[connects.<name>]`",
        "| `ports` | list of number |  |",
    ] {
        assert!(shown.contains(expected), "{expected}\n{shown}");
    }
    assert!(!shown.contains("never"));
}
