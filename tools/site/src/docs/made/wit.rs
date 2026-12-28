use std::path::{Path, PathBuf};

use super::Rows;
use crate::error::{Error, Result, read};
use crate::sources::Sources;

const FOLDERS: [&str; 6] = ["platform", "http", "page", "serve", "service", "shell"];
const OFFERS: &str = "docs/platform-2/capabilities.md";
const OFFERS_UNDER: &str = "Interfaces";
const RULES: &str = "docs/platform-2/interfaces/README.md";
const RULES_UNDER: &str = "Decisions";
const PLATFORM: &str = "acloud:platform";
const INSET: &str = "    ";
const USE: &str = "    use ";

struct Interface {
    package: String,
    name: String,
    functions: String,
    types: String,
}

pub fn text(sources: &Sources) -> Result<String> {
    let offers = Rows::read(sources, OFFERS, OFFERS_UNDER)?;
    let rules = Rows::read(sources, RULES, RULES_UNDER)?;
    let root = sources["sdk"].root.join("wit");
    let mut shown = String::new();
    for file in files(&root)? {
        let text = read(&file)?;
        let found =
            interfaces(&text).ok_or_else(|| Error::about(file.display(), "is no plain WIT"))?;
        for one in found {
            shown.push_str(&section(&one, &offers, &rules));
        }
    }
    Ok(shown)
}

fn files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut all = Vec::new();
    let mut known = Vec::new();
    for folder in listed(root)? {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let at = FOLDERS.iter().position(|one| *one == name);
        let at = at.ok_or_else(|| Error::about("the reference knows no package", &name))?;
        let mut files = listed(&folder)?;
        files.sort_by_key(|file| (!file.ends_with("types.wit"), file.clone()));
        known.push((at, files));
    }
    known.sort_by_key(|(at, _)| *at);
    all.extend(known.into_iter().flat_map(|(_, files)| files));
    Ok(all)
}

fn listed(folder: &Path) -> Result<Vec<PathBuf>> {
    let wrong = |cause| Error::about(folder.display(), cause);
    let entries = std::fs::read_dir(folder).map_err(wrong)?;
    entries
        .map(|entry| Ok(entry.map_err(wrong)?.path()))
        .collect()
}

fn section(one: &Interface, offers: &Rows, rules: &Rows) -> String {
    let is_platform = one.package == PLATFORM;
    let (title, spoken) = if is_platform {
        (one.name.clone(), one.name.as_str())
    } else {
        (
            format!("{}/{}", one.package, one.name),
            one.package.as_str(),
        )
    };
    let mut shown = format!("## {title}\n\n");
    if is_platform {
        for said in offers.about(spoken) {
            shown.push_str(&format!("{}.\n\n", said.trim_end_matches('.')));
        }
    }
    for (label, code) in [("Functions", &one.functions), ("Types", &one.types)] {
        if !code.is_empty() {
            shown.push_str(&format!("**{label}**\n\n```wit\n{code}```\n\n"));
        }
    }
    for said in rules.about(spoken) {
        shown.push_str(&format!("{}.\n\n", said.trim_end_matches('.')));
    }
    shown
}

fn interfaces(text: &str) -> Option<Vec<Interface>> {
    let mut lines = text.lines();
    let first = lines.next()?.strip_prefix("package ")?;
    let package = first.split('@').next()?.to_owned();
    let mut found = Vec::new();
    while let Some(line) = lines.next() {
        if line.is_empty() {
            continue;
        }
        let name = line.strip_prefix("interface ")?.strip_suffix(" {")?;
        let mut one = Interface {
            package: package.clone(),
            name: name.to_owned(),
            functions: String::new(),
            types: String::new(),
        };
        let body = lines.by_ref().take_while(|line| *line != "}");
        sorted(body, &mut one)?;
        found.push(one);
    }
    Some(found)
}

fn sorted<'a>(body: impl Iterator<Item = &'a str>, one: &mut Interface) -> Option<()> {
    let mut item = String::new();
    let is_said = |line: &&str| !line.is_empty() && !line.starts_with(USE);
    for line in body.filter(is_said) {
        let line = line.strip_prefix(INSET)?;
        item.push_str(line);
        item.push('\n');
        let is_open = line.starts_with(' ') || line.starts_with("///") || line.ends_with('{');
        if is_open {
            continue;
        }
        let whole = std::mem::take(&mut item);
        if line.contains(": func(") {
            one.functions.push_str(&whole);
        } else {
            if !one.types.is_empty() {
                one.types.push('\n');
            }
            one.types.push_str(&whole);
        }
    }
    item.is_empty().then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "package a:b@1.0.0;\n\ninterface c {\n    use d.{e};\n\n    record f {\n        g: string,\n    }\n\n    /// Says it.\n    h: func(i: f) -> bool;\n}\n\ninterface j {\n    k: func();\n}\n";

    #[test]
    fn functions_and_types_of_every_interface_are_told_apart() {
        let found = interfaces(TEXT).unwrap();

        assert_eq!(found.len(), 2);
        assert_eq!(found[0].functions, "/// Says it.\nh: func(i: f) -> bool;\n");
        assert_eq!(found[0].types, "record f {\n    g: string,\n}\n");
        assert_eq!((found[1].name.as_str(), found[1].types.as_str()), ("j", ""));
    }

    #[test]
    fn a_file_written_otherwise_is_refused_and_not_half_shown() {
        for text in [
            "interface c {\n}\n",
            "package a:b@1.0.0;\nworld c {\n}\n",
            "package a:b@1.0.0;\ninterface c {\n  short: func();\n}\n",
            "package a:b@1.0.0;\ninterface c {\n    record d {\n}\n",
        ] {
            assert!(interfaces(text).is_none(), "{text}");
        }
    }
}
