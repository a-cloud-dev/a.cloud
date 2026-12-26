use crate::error::{Error, Result};
use crate::repo::Repo;
use std::collections::BTreeSet;
use syn::{Fields, Item};

pub struct RustType {
    pub name: String,
    pub fields: Option<BTreeSet<String>>,
    pub file: String,
    pub line: usize,
}

pub struct TsType {
    pub name: String,
    pub fields: Option<BTreeSet<String>>,
    pub line: usize,
}

pub fn rust_types(repo: &Repo) -> Result<Vec<RustType>> {
    let mut types = Vec::new();
    for file in repo.files("crates/api/src", &["rs"])? {
        let parsed =
            syn::parse_file(&file.text).map_err(|e| Error::new(format!("{}: {e}", file.rel)))?;
        for item in parsed.items {
            if let Some(found) = rust_type(&file.rel, &item) {
                types.push(found);
            }
        }
    }
    Ok(types)
}

fn rust_type(file: &str, item: &Item) -> Option<RustType> {
    let (ident, attrs, fields) = match item {
        Item::Struct(s) => (&s.ident, &s.attrs, Some(&s.fields)),
        Item::Enum(e) => (&e.ident, &e.attrs, None),
        _ => return None,
    };
    if !derives_ts(attrs) {
        return None;
    }
    let rename_all = serde_rename_all(attrs);
    let flattened = fields.is_some_and(|f| {
        f.iter()
            .any(|field| has_serde_flag(&field.attrs, "flatten"))
    });
    let names = match fields {
        Some(Fields::Named(named)) if !flattened => Some(
            named
                .named
                .iter()
                .filter(|f| !has_serde_flag(&f.attrs, "skip") && !has_ts_flag(&f.attrs, "skip"))
                .filter_map(|f| {
                    let name = f.ident.as_ref()?.to_string();
                    Some(
                        field_rename(&f.attrs)
                            .unwrap_or_else(|| apply_case(&name, rename_all.as_deref())),
                    )
                })
                .collect(),
        ),
        _ => None,
    };
    Some(RustType {
        name: ts_rename(attrs).unwrap_or_else(|| ident.to_string()),
        fields: names,
        file: file.to_owned(),
        line: ident.span().start().line,
    })
}

fn derives_ts(attrs: &[syn::Attribute]) -> bool {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("derive"))
        .any(|attr| {
            let mut found = false;
            let _ = attr.parse_nested_meta(|meta| {
                found |= meta.path.is_ident("TS");
                Ok(())
            });
            found
        })
}

fn serde_rename_all(attrs: &[syn::Attribute]) -> Option<String> {
    string_option(attrs, "serde", "rename_all")
}

fn field_rename(attrs: &[syn::Attribute]) -> Option<String> {
    string_option(attrs, "serde", "rename").or_else(|| string_option(attrs, "ts", "rename"))
}

fn ts_rename(attrs: &[syn::Attribute]) -> Option<String> {
    string_option(attrs, "ts", "rename")
}

fn string_option(attrs: &[syn::Attribute], attribute: &str, key: &str) -> Option<String> {
    let mut value = None;
    for attr in attrs.iter().filter(|a| a.path().is_ident(attribute)) {
        let _ = attr.parse_nested_meta(|meta| {
            if meta.input.peek(syn::Token![=]) {
                let lit: syn::Expr = meta.value()?.parse()?;
                if meta.path.is_ident(key)
                    && let syn::Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Str(s),
                        ..
                    }) = &lit
                {
                    value = Some(s.value());
                }
            }
            Ok(())
        });
    }
    value
}

fn has_serde_flag(attrs: &[syn::Attribute], flag: &str) -> bool {
    has_flag(attrs, "serde", flag)
}

fn has_ts_flag(attrs: &[syn::Attribute], flag: &str) -> bool {
    has_flag(attrs, "ts", flag)
}

fn has_flag(attrs: &[syn::Attribute], attribute: &str, flag: &str) -> bool {
    let mut found = false;
    for attr in attrs.iter().filter(|a| a.path().is_ident(attribute)) {
        let _ = attr.parse_nested_meta(|meta| {
            found |= meta.path.is_ident(flag);
            if meta.input.peek(syn::Token![=]) {
                meta.value()?.parse::<syn::Expr>()?;
            }
            Ok(())
        });
    }
    found
}

fn apply_case(name: &str, rule: Option<&str>) -> String {
    match rule {
        Some("camelCase") => {
            let mut out = String::new();
            let mut upper = false;
            for c in name.chars() {
                if c == '_' {
                    upper = true;
                } else if upper {
                    out.extend(c.to_uppercase());
                    upper = false;
                } else {
                    out.push(c);
                }
            }
            out
        }
        _ => name.to_owned(),
    }
}

pub fn ts_types(text: &str) -> Vec<TsType> {
    let mut found = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut index = 0;
    while index < lines.len() {
        if let Some(rest) = lines[index].strip_prefix("export type ")
            && let Some((name, first)) = rest.split_once(" =")
        {
            let mut body = first.to_owned();
            let line = index + 1;
            while !body.trim_end().ends_with(';') && index + 1 < lines.len() {
                index += 1;
                body.push('\n');
                body.push_str(lines[index]);
            }
            found.push(TsType {
                name: name.trim().to_owned(),
                fields: object_keys(body.trim()),
                line,
            });
        }
        index += 1;
    }
    found
}

fn object_keys(body: &str) -> Option<BTreeSet<String>> {
    let inner = body.strip_prefix('{')?;
    let mut keys = BTreeSet::new();
    let (mut depth, mut expecting) = (1usize, true);
    for (at, c) in inner.char_indices() {
        match c {
            '{' | '[' | '(' | '<' => depth += 1,
            '}' | ']' | ')' | '>' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            ',' if depth == 1 => expecting = true,
            c if expecting && depth == 1 && (c.is_alphanumeric() || c == '_' || c == '"') => {
                let rest = &inner[at..];
                let key: String = rest
                    .chars()
                    .take_while(|ch| ch.is_alphanumeric() || *ch == '_' || *ch == '"')
                    .collect();
                keys.insert(key.trim_matches('"').to_owned());
                expecting = false;
            }
            _ => {}
        }
    }
    Some(keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    const RUST: &str = "#[derive(Clone, TS)]\n#[serde(rename_all = \"camelCase\")]\npub struct Me {\n    pub id: i64,\n    pub display_name: String,\n}\n#[derive(TS)]\npub enum Role { Viewer }\npub struct NotExported { pub x: i64 }\n";

    #[test]
    fn rust_types_use_serde_names_and_skip_underived_items() {
        let dir = fixture(&[("crates/api/src/lib.rs", RUST)]);
        let types = rust_types(&Repo::new(dir.path())).unwrap();
        assert_eq!(types.len(), 2);
        assert_eq!(types[0].name, "Me");
        assert_eq!(types[0].line, 3);
        let fields: Vec<&str> = types[0]
            .fields
            .iter()
            .flatten()
            .map(String::as_str)
            .collect();
        assert_eq!(fields, ["displayName", "id"]);
        assert!(types[1].fields.is_none());
    }

    #[test]
    fn typescript_object_keys_ignore_nested_objects_and_unions() {
        let ts = "// header\n\nexport type Me = { id: number, displayName: string, usage: { used: number, }, tags: Array<{ a: 1 }>, };\n\nexport type Role = \"viewer\" | \"editor\";\n";
        let types = ts_types(ts);
        assert_eq!(types.len(), 2);
        let keys: Vec<&str> = types[0]
            .fields
            .iter()
            .flatten()
            .map(String::as_str)
            .collect();
        assert_eq!(keys, ["displayName", "id", "tags", "usage"]);
        assert!(types[1].fields.is_none());
    }
}
