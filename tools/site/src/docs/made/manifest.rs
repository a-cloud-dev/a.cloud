use std::collections::BTreeMap;
use std::path::Path;

use syn::{Attribute, Expr, Field, Fields, GenericArgument, Item, Lit, Meta, PathArguments, Type};

use crate::error::{Error, Result, read};

const FOLDER: &str = "crates/acloud-cli/src";
const FILE: &str = "declared.rs";
const GUIDE: &str = "guide";
const TOP: &str = "Declared";
const TEXTS: &str = "Translated";

type Items = BTreeMap<String, Item>;

pub fn text(root: &Path) -> Result<String> {
    let items = items(&root.join(FOLDER))?;
    let guide = Guide::read(&root.join(GUIDE))?;
    let whole = read(&root.join(FOLDER).join(FILE))?;
    let whole = syn::parse_file(&whole).map_err(|cause| Error::about(FILE, cause))?;
    let mut shown = format!("# plugin.toml\n\n{}\n\n", said(&whole.attrs));
    for field in fields(&items, TOP)? {
        shown.push_str(&section(field, &items, &guide)?);
    }
    Ok(shown)
}

fn items(folder: &Path) -> Result<Items> {
    let mut all = Items::new();
    for (path, text) in texts(folder, "rs")? {
        let file = syn::parse_file(&text).map_err(|cause| Error::about(&path, cause))?;
        for item in file.items {
            let name = match &item {
                Item::Struct(one) if reads(&one.attrs) => one.ident.to_string(),
                Item::Enum(one) if reads(&one.attrs) => one.ident.to_string(),
                _ => continue,
            };
            all.insert(name, item);
        }
    }
    Ok(all)
}

fn texts(folder: &Path, ending: &str) -> Result<Vec<(String, String)>> {
    let wrong = |cause| Error::about(folder.display(), cause);
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(wrong)? {
        let path = entry.map_err(wrong)?.path();
        if path.extension().is_some_and(|one| one == ending) {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            found.push((name.into_owned(), read(&path)?));
        }
    }
    found.sort();
    Ok(found)
}

fn reads(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|one| {
        let Meta::List(list) = &one.meta else {
            return false;
        };
        list.path.is_ident("derive") && list.tokens.to_string().contains("Deserialize")
    })
}

fn fields<'a>(items: &'a Items, name: &str) -> Result<Vec<&'a Field>> {
    match items.get(name) {
        Some(Item::Struct(one)) => Ok(one.fields.iter().collect()),
        _ => Err(Error::about("the SDK has no such struct", name)),
    }
}

fn section(field: &Field, items: &Items, guide: &Guide) -> Result<String> {
    let name = name_of(field);
    let (outer, inner) = unwrapped(&field.ty);
    let head = match outer {
        "BTreeMap" if inner == "String" => format!("[{name}]"),
        "BTreeMap" => format!("[{name}.<name>]"),
        "Vec" => format!("[[{name}]]"),
        _ => format!("[{name}]"),
    };
    let mut shown = format!("## `{head}`\n\n");
    let of_type = items.get(&inner).map(attributes).unwrap_or_default();
    let own = said(&field.attrs);
    let said = if own.is_empty() { said(of_type) } else { own };
    if !said.is_empty() {
        shown.push_str(&format!("{said}\n\n"));
    }
    if let Some(example) = guide.example(&name) {
        shown.push_str(&example);
    }
    if items.contains_key(&inner) {
        shown.push_str("| Key | Value | What it is |\n| --- | --- | --- |\n");
        rows(&inner, "", items, &mut shown)?;
        shown.push('\n');
    } else {
        let value = if inner == TEXTS {
            "Each language is a key and its text the value."
        } else {
            "Each name is a key and its text the value."
        };
        shown.push_str(&format!("{value}\n\n"));
    }
    Ok(shown)
}

fn rows(name: &str, before: &str, items: &Items, shown: &mut String) -> Result<()> {
    for field in fields(items, name)? {
        let key = format!("{before}{}", name_of(field));
        let (outer, inner) = unwrapped(&field.ty);
        let need = if outer == "Option" || has(&field.attrs, "default") {
            ""
        } else {
            ", needed"
        };
        let is_table = matches!(items.get(&inner), Some(Item::Struct(_)));
        let value = match (outer, is_table) {
            ("Vec", true) => "list of tables".to_owned(),
            (_, true) => "table".to_owned(),
            ("BTreeMap", false) => "one text per language".to_owned(),
            ("Vec", false) => format!("list of {}", plain(&inner, items)),
            _ => plain(&inner, items),
        };
        shown.push_str(&format!(
            "| `{key}` | {value}{need} | {} |\n",
            said(&field.attrs)
        ));
        if is_table {
            rows(&inner, &format!("{key}."), items, shown)?;
        }
    }
    Ok(())
}

fn plain(name: &str, items: &Items) -> String {
    match name {
        "String" => "text".to_owned(),
        "bool" => "`true` or `false`".to_owned(),
        TEXTS => "one text per language".to_owned(),
        "u16" => "number".to_owned(),
        _ => match items.get(name) {
            Some(Item::Enum(one)) => {
                let kinds = one.variants.iter().map(|variant| match &variant.fields {
                    Fields::Unnamed(inside) => {
                        let of = inside.unnamed.first().map(|field| unwrapped(&field.ty));
                        let of = of.map_or(String::new(), |(outer, inner)| match outer {
                            "Vec" => format!("list of {}", plain(&inner, items)),
                            _ => plain(&inner, items),
                        });
                        let about = said(&variant.attrs);
                        if about.is_empty() {
                            of
                        } else {
                            about.trim_end_matches('.').to_lowercase()
                        }
                    }
                    _ => format!(
                        "`{}`",
                        renamed(&variant.attrs).unwrap_or_else(|| variant.ident.to_string())
                    ),
                });
                kinds.collect::<Vec<_>>().join(" or ")
            }
            _ => name.to_owned(),
        },
    }
}

fn attributes(item: &Item) -> &[Attribute] {
    match item {
        Item::Struct(one) => &one.attrs,
        Item::Enum(one) => &one.attrs,
        _ => &[],
    }
}

fn name_of(field: &Field) -> String {
    let own = || field.ident.as_ref().map(ToString::to_string);
    renamed(&field.attrs).or_else(own).unwrap_or_default()
}

fn unwrapped(of: &Type) -> (&'static str, String) {
    let Type::Path(path) = of else {
        return ("", String::new());
    };
    let Some(last) = path.path.segments.last() else {
        return ("", String::new());
    };
    let name = last.ident.to_string();
    let PathArguments::AngleBracketed(inside) = &last.arguments else {
        return ("", name);
    };
    let outer = match name.as_str() {
        "Vec" => "Vec",
        "Option" => "Option",
        "BTreeMap" => "BTreeMap",
        _ => return ("", name),
    };
    let inner = inside.args.iter().rev().find_map(|one| match one {
        GenericArgument::Type(one) => Some(unwrapped(one).1),
        _ => None,
    });
    (outer, inner.unwrap_or_default())
}

fn said(attributes: &[Attribute]) -> String {
    let lines = attributes.iter().filter_map(|one| {
        let Meta::NameValue(pair) = &one.meta else {
            return None;
        };
        match &pair.value {
            Expr::Lit(text) if pair.path.is_ident("doc") => match &text.lit {
                Lit::Str(text) => Some(text.value().trim().to_owned()),
                _ => None,
            },
            _ => None,
        }
    });
    lines.collect::<Vec<_>>().join(" ")
}

fn serde(attributes: &[Attribute]) -> impl Iterator<Item = String> {
    attributes.iter().filter_map(|one| match &one.meta {
        Meta::List(list) if list.path.is_ident("serde") => Some(list.tokens.to_string()),
        _ => None,
    })
}

fn has(attributes: &[Attribute], word: &str) -> bool {
    serde(attributes).any(|said| said.split(',').any(|part| part.trim() == word))
}

fn renamed(attributes: &[Attribute]) -> Option<String> {
    serde(attributes).find_map(|said| {
        let rest = said.split("rename = \"").nth(1)?;
        rest.split('"').next().map(str::to_owned)
    })
}

struct Guide(Vec<(String, String)>);

impl Guide {
    fn read(folder: &Path) -> Result<Self> {
        texts(folder, "md").map(Self)
    }

    fn example(&self, name: &str) -> Option<String> {
        let heads = [
            format!("[{name}]"),
            format!("[{name}."),
            format!("[[{name}]]"),
        ];
        let is_head = |line: &str| line.starts_with('[');
        let is_own = |line: &str| {
            heads.iter().any(|head| line.starts_with(head))
                || line.starts_with(&format!("[[{name}."))
        };
        self.0.iter().find_map(|(file, text)| {
            let blocks = text.split("```toml").skip(1);
            let blocks = blocks.filter_map(|block| block.split("```").next());
            let lines = blocks.filter_map(|block| {
                let start = block.lines().position(is_own)?;
                let rest = block.lines().skip(start);
                let own = rest.take_while(|line| !is_head(line) || is_own(line));
                Some(own.collect::<Vec<_>>().join("\n"))
            });
            let example = lines.min_by_key(String::len)?;
            Some(format!(
                "```toml\n{}\n```\n\nMore in [the guide](../../../{GUIDE}/{file}).\n\n",
                example.trim_end()
            ))
        })
    }
}

#[cfg(test)]
mod tests;
