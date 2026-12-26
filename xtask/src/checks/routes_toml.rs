use crate::error::{Error, Result};
use crate::repo::Repo;
use regex::Regex;

pub const PATH: &str = "crates/api/routes.toml";
const TABLES: &[&str] = &["pages", "visits", "http", "streams", "nextcloud"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Table {
    Pages,
    Visits,
    Http,
    Streams,
    Nextcloud,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trail {
    Missing,
    Unreasoned,
    Said,
}

#[derive(Clone, Debug)]
pub struct Route {
    pub table: Table,
    pub method: String,
    pub path: String,
    pub line: usize,
    pub page: Option<String>,
    pub caller: Option<String>,
    pub types: Vec<String>,
    pub trail: Trail,
}

impl Route {
    pub fn key(&self) -> String {
        format!("{} {}", self.method, self.path)
    }

    pub fn used_by_frontend_code(&self) -> bool {
        !matches!(self.table, Table::Pages | Table::Nextcloud) && self.caller.is_none()
    }
}

pub struct Contract {
    pub routes: Vec<Route>,
    pub shared_types: Vec<String>,
}

pub fn load(repo: &Repo) -> Result<Option<Contract>> {
    let Some(text) = repo.read(PATH)? else {
        return Ok(None);
    };
    let root: toml::Table = text
        .parse()
        .map_err(|e| Error::new(format!("{PATH}: {e}")))?;
    let mut routes = Vec::new();
    for (name, table) in TABLES.iter().zip([
        Table::Pages,
        Table::Visits,
        Table::Http,
        Table::Streams,
        Table::Nextcloud,
    ]) {
        let Some(entries) = root.get(*name).and_then(toml::Value::as_table) else {
            continue;
        };
        for (key, value) in entries {
            routes.push(route(&text, table, key, value)?);
        }
    }
    routes.sort_by_key(|r| r.line);
    let shared_types = root
        .get("shared_props")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flatten()
        .flat_map(|(_, v)| type_names(v.as_str().unwrap_or("")))
        .collect();
    Ok(Some(Contract {
        routes,
        shared_types,
    }))
}

fn route(text: &str, table: Table, key: &str, value: &toml::Value) -> Result<Route> {
    let (method, path) = key
        .split_once(' ')
        .ok_or_else(|| Error::new(format!("{PATH}: key `{key}` must look like `GET /path`")))?;
    let field = |name: &str| value.get(name).and_then(toml::Value::as_str);
    let mut types = Vec::new();
    for name in ["props", "input", "output"] {
        types.extend(type_names(field(name).unwrap_or("")));
    }
    Ok(Route {
        table,
        method: method.to_owned(),
        path: path.to_owned(),
        line: text
            .lines()
            .position(|l| l.starts_with(&format!("\"{key}\"")))
            .map_or(1, |i| i + 1),
        page: field("page").map(str::to_owned),
        caller: field("caller").map(str::to_owned),
        types,
        trail: value.get("trail").map_or(Trail::Missing, trail),
    })
}

fn trail(value: &toml::Value) -> Trail {
    let reason = value.get("none").and_then(toml::Value::as_str);
    if reason.is_some_and(|why| why.trim().is_empty()) {
        return Trail::Unreasoned;
    }
    Trail::Said
}

fn type_names(description: &str) -> Vec<String> {
    let head = description.split(';').next().unwrap_or("");
    let Ok(pattern) = Regex::new(r"\b[A-Z][A-Za-z0-9]+\b") else {
        return Vec::new();
    };
    pattern
        .find_iter(head)
        .map(|m| m.as_str().to_owned())
        .collect()
}

pub fn normalize(path: &str) -> String {
    path.split('/')
        .map(|segment| {
            if (segment.starts_with('{') && segment.ends_with('}')) || segment.starts_with(':') {
                "{}"
            } else {
                segment
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::fixture;

    const SAMPLE: &str = "[pages]\n\"GET /files\" = { page = \"files/Folder\", props = \"view: FolderView\", access = \"session\" }\n\"GET /\" = { redirect = \"/files\", access = \"session\" }\n[shared_props]\nme = \"Me | null\"\n[streams]\n\"PUT /files\" = { input = \"raw body; ?parentId=\", output = \"FileEntry\", access = \"session\" }\n";

    #[test]
    fn tables_pages_types_and_lines_are_read() {
        let dir = fixture(&[(PATH, SAMPLE)]);
        let contract = load(&Repo::new(dir.path())).unwrap().unwrap();
        assert_eq!(contract.routes.len(), 3);
        assert_eq!(contract.routes[0].page.as_deref(), Some("files/Folder"));
        assert_eq!(contract.routes[0].types, ["FolderView"]);
        assert_eq!(contract.routes[0].line, 2);
        assert_eq!(contract.routes[2].types, ["FileEntry"]);
        assert_eq!(contract.shared_types, ["Me"]);
    }

    #[test]
    fn normalize_unifies_parameter_styles() {
        assert_eq!(normalize("/files/{id}/x"), "/files/{}/x");
        assert_eq!(normalize("/files/:id/x"), "/files/{}/x");
    }

    #[test]
    fn malformed_keys_are_errors() {
        let dir = fixture(&[(PATH, "[pages]\n\"nospace\" = { }\n")]);
        assert!(load(&Repo::new(dir.path())).is_err());
    }
}
