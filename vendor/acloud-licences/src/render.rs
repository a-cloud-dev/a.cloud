use std::collections::BTreeMap;

use crate::{Kind, Package};

const LINE: &str = "========================================================================";
const SOURCE_OFFERED: [&str; 4] = ["MPL-", "LGPL-", "GPL-", "CC-BY-SA-"];

fn same(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Data => "data",
        Kind::Rust => "Rust",
        Kind::Npm => "npm",
    }
}

fn entry(package: &Package) -> String {
    format!(
        "{} ({}, {})\n  {}\n",
        package.label(),
        kind(package.kind),
        package.licence,
        package.source
    )
}

fn section(out: &mut String, title: &str, all: &[&Package], belongs: impl Fn(&Package) -> bool) {
    let entries: String = all
        .iter()
        .filter(|package| belongs(package))
        .map(|package| entry(package))
        .collect();
    if !entries.is_empty() {
        out.push_str(&format!("\n{LINE}\n{title}\n{LINE}\n\n{entries}"));
    }
}

fn is_source_offered(package: &Package) -> bool {
    SOURCE_OFFERED
        .iter()
        .any(|name| package.licence.contains(name))
}

pub fn render(title: &str, packages: &[Package]) -> String {
    let mut ordered: Vec<&Package> = packages.iter().collect();
    ordered.sort();
    ordered.dedup();
    let mut groups: BTreeMap<String, (&str, Vec<&Package>)> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for package in &ordered {
        for text in &package.texts {
            let key = same(text);
            let group = groups.entry(key.clone()).or_insert_with(|| {
                order.push(key);
                (text, Vec::new())
            });
            if group.1.last() != Some(package) {
                group.1.push(package);
            }
        }
    }
    let mut out = format!(
        "{title}\n\n{} packages, {} texts. Equal texts stand here once, with all their packages below.\n",
        ordered.len(),
        order.len()
    );
    section(
        &mut out,
        "Source code: these parts are used unchanged, their source is at the address below",
        &ordered,
        is_source_offered,
    );
    section(
        &mut out,
        "Without a text: these packages name a licence but carry no text",
        &ordered,
        |package| package.open.is_some(),
    );
    section(
        &mut out,
        "Held back: these parts are only in images that are not published",
        &ordered,
        |package| package.held.is_some(),
    );
    section(
        &mut out,
        "Free of conditions: these parts ask for no text",
        &ordered,
        |package| package.texts.is_empty() && package.open.is_none(),
    );
    for key in &order {
        if let Some((text, used)) = groups.get(key) {
            out.push_str(&format!("\n{LINE}\n\n{text}\n\nApplies to:\n\n"));
            for package in used {
                out.push_str(&entry(package));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(name: &str, licence: &str, texts: &[&str]) -> Package {
        Package {
            name: name.to_owned(),
            version: "1.0.0".to_owned(),
            kind: Kind::Rust,
            licence: licence.to_owned(),
            source: format!("https://example.test/{name}"),
            texts: texts.iter().map(|text| (*text).to_owned()).collect(),
            open: None,
            held: None,
        }
    }

    #[test]
    fn equal_texts_stand_once_with_all_their_packages_below() {
        let packages = [
            package("b", "MIT", &["Permission\nis granted"]),
            package("a", "MIT", &["Permission is  granted", "A notice"]),
        ];

        let file = render("Texts", &packages);

        assert_eq!(file.matches("granted").count(), 1);
        let (_, below) = file.split_once("granted").unwrap_or_default();
        assert!(below.find("a 1.0.0") < below.find("b 1.0.0"));
        assert!(file.contains("A notice"));
        assert!(file.contains("2 packages, 2 texts"));
    }

    #[test]
    fn the_order_the_packages_come_in_changes_nothing() {
        let (a, b) = (package("a", "MIT", &["x"]), package("b", "ISC", &["y"]));

        assert_eq!(render("T", &[a.clone(), b.clone()]), render("T", &[b, a]));
    }

    #[test]
    fn parts_under_the_mozilla_licence_say_where_their_source_is() {
        let file = render("T", &[package("m", "MPL-2.0", &["the text"])]);

        let (_, after) = file.split_once("Source code:").unwrap_or_default();
        assert!(after.contains("https://example.test/m"));
    }

    #[test]
    fn a_part_without_conditions_is_named_too() {
        let free = render("T", &[package("words", "CC0-1.0", &[])]);

        assert!(free.contains("Free of conditions"));
        assert!(free.contains("words 1"));
    }

    #[test]
    fn a_part_that_is_held_back_is_named() {
        let mut held = package("o", "MIT", &["A"]);
        held.held = Some("not looked at yet".to_owned());

        assert!(render("T", &[held]).contains("Held back"));
    }

    #[test]
    fn an_open_package_is_named_and_never_hidden() {
        let mut open = package("o", "MIT", &[]);
        open.open = Some("the copyright line is not known".to_owned());

        assert!(render("T", &[open]).contains("Without a text"));
    }
}
