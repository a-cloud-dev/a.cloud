mod manifest;
mod wit;

use super::links::beside;
use crate::error::{Error, Result};
use crate::sources::Sources;

const INTERFACES: &str = "wit";
const MANIFEST: &str = "crates/acloud-cli/src/declared.rs";

pub fn text(sources: &Sources, name: &str, file: &str) -> Result<Option<String>> {
    match (name, file) {
        ("sdk", INTERFACES) => wit::text(sources).map(Some),
        ("sdk", MANIFEST) => manifest::text(&sources["sdk"].root).map(Some),
        _ => Ok(None),
    }
}

struct Rows(Vec<(String, String)>);

impl Rows {
    fn read(sources: &Sources, file: &str, heading: &str) -> Result<Self> {
        let core = sources
            .get("core")
            .ok_or_else(|| Error::new("there is no source called core"))?;
        let text = crate::error::read(&core.root.join(file))?;
        let part = text.split_once(&format!("\n## {heading}\n"));
        let (_, part) =
            part.ok_or_else(|| Error::about(file, format!("has no part “{heading}”")))?;
        let part = part.split("\n## ").next().unwrap_or_default();
        let rows = part.lines().filter_map(|line| {
            let inside = line.strip_prefix("| ")?.strip_suffix(" |")?;
            inside.split_once(" | ")
        });
        let rows = rows.map(|(key, said)| Ok((key.to_owned(), from_anywhere(said, file)?)));
        Ok(Self(rows.collect::<Result<_>>()?))
    }

    fn about(&self, name: &str) -> impl Iterator<Item = &str> {
        let whole = format!("`{name}`");
        let part = format!("`{name}.");
        let rows = self.0.iter();
        rows.filter(move |(key, _)| key.contains(&whole) || key.contains(&part))
            .map(|(_, said)| said.as_str())
    }
}

fn from_anywhere(said: &str, file: &str) -> Result<String> {
    let mut parts = said.split("](");
    let mut shown = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        shown.push_str("](");
        if !part.contains("://") {
            shown.push_str("core:");
            let (to, rest) = part.split_once(')').unwrap_or((part, ""));
            let (to, anchor) = to.split_once('#').unwrap_or((to, ""));
            shown.push_str(&beside(file, to)?);
            if !anchor.is_empty() {
                shown.push_str(&format!("#{anchor}"));
            }
            shown.push_str(&format!("){rest}"));
        } else {
            shown.push_str(part);
        }
    }
    Ok(shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_of_the_core_still_leads_there_from_another_text() {
        let said = "see [a](outside.md#x) and [b](https://example.org/).";

        let shown = from_anywhere(said, "docs/p/one.md").unwrap();

        assert_eq!(
            shown,
            "see [a](core:docs/p/outside.md#x) and [b](https://example.org/)."
        );
    }

    #[test]
    fn a_row_speaks_of_the_interface_it_names() {
        let rows = Rows(vec![
            ("`files`".into(), "one".into()),
            ("`files.open`".into(), "two".into()),
            ("`filesystem`".into(), "three".into()),
        ]);

        assert_eq!(rows.about("files").collect::<Vec<_>>(), ["one", "two"]);
    }
}
