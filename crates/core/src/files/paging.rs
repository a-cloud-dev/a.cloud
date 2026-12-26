use std::cmp::Ordering;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

const DEFAULT_LIMIT: usize = 200;
const MAX_LIMIT: usize = 500;
pub const MAX_SELECTION: usize = 10_000;
const DAY: i64 = 86_400;

#[derive(Clone, Debug, sqlx::FromRow)]
pub struct Light {
    pub id: i64,
    pub name: String,
    pub is_dir: bool,
    pub size: i64,
    pub mime: String,
    pub mtime: i64,
    pub owner_id: i64,
    pub owner_name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Modified,
    Size,
}

#[derive(Clone, Debug, Default)]
pub struct PageQuery {
    pub sort: Option<String>,
    pub dir: Option<String>,
    pub kind: Option<String>,
    pub people: Option<i64>,
    pub modified: Option<String>,
    pub name: Option<String>,
    pub after: Option<String>,
    pub limit: Option<usize>,
    pub start_at: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub total: i64,
    pub folders: i64,
    pub ids: Vec<i64>,
    pub next: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Cursor {
    id: i64,
    is_dir: bool,
    name: String,
    number: i64,
}

struct Resolved<'a> {
    key: SortKey,
    descending: bool,
    kind: Option<&'a str>,
    people: Option<i64>,
    window: Option<i64>,
    name: String,
    limit: usize,
}

impl PageQuery {
    pub fn validate(&self) -> Result<()> {
        resolve(self).map(|_| ())
    }
}

fn invalid(reason: &str) -> Error {
    Error::invalid("query", reason)
}

fn resolve(query: &PageQuery) -> Result<Resolved<'_>> {
    let key = match query.sort.as_deref() {
        None | Some("name") => SortKey::Name,
        Some("modified") => SortKey::Modified,
        Some("size") => SortKey::Size,
        Some(_) => return Err(invalid("sort is name, modified or size")),
    };
    let descending = match query.dir.as_deref() {
        None | Some("asc") => false,
        Some("desc") => true,
        Some(_) => return Err(invalid("dir is asc or desc")),
    };
    let window = match query.modified.as_deref().filter(|value| !value.is_empty()) {
        None => None,
        Some("today") => Some(DAY),
        Some("week") => Some(7 * DAY),
        Some("month") => Some(30 * DAY),
        Some("year") => Some(365 * DAY),
        Some(_) => return Err(invalid("modified is today, week, month or year")),
    };
    let kind = query.kind.as_deref().filter(|value| !value.is_empty());
    if let Some(kind) = kind
        && !KINDS.contains(&kind)
    {
        return Err(invalid("unknown kind"));
    }

    Ok(Resolved {
        key,
        descending,
        kind,
        people: query.people,
        window,
        name: query
            .name
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_lowercase(),
        limit: query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT),
    })
}

const KINDS: [&str; 9] = [
    "folder", "doc", "sheet", "slides", "pdf", "image", "video", "audio", "archive",
];

fn extension_kind(name: &str) -> Option<&'static str> {
    let (_, extension) = name.rsplit_once('.').filter(|(stem, _)| !stem.is_empty())?;
    Some(match extension.to_lowercase().as_str() {
        "pdf" => "pdf",
        "doc" | "docx" | "odt" | "rtf" | "txt" | "md" | "log" => "doc",
        "xls" | "xlsx" | "ods" | "csv" => "sheet",
        "ppt" | "pptx" | "odp" => "slides",
        "zip" | "gz" | "tar" | "7z" | "rar" => "archive",
        _ => return None,
    })
}

fn kind_of(item: &Light) -> &'static str {
    if item.is_dir {
        return "folder";
    }
    for (prefix, kind) in [
        ("image/", "image"),
        ("video/", "video"),
        ("audio/", "audio"),
    ] {
        if item.mime.starts_with(prefix) {
            return kind;
        }
    }
    if item.mime == "application/pdf" {
        return "pdf";
    }
    match extension_kind(&item.name) {
        Some(kind) => kind,
        None if item.mime.starts_with("text/") => "doc",
        None => "file",
    }
}

fn natural_key(name: &str) -> Vec<u8> {
    let mut key = Vec::with_capacity(name.len() + 4);
    let mut chars = name.chars().peekable();
    while let Some(next) = chars.next() {
        if next.is_ascii_digit() {
            let mut digits = String::from(next);
            while let Some(more) = chars.peek().copied().filter(char::is_ascii_digit) {
                digits.push(more);
                chars.next();
            }
            let trimmed = digits.trim_start_matches('0');
            key.push(1);
            key.push(u8::try_from(trimmed.len()).unwrap_or(u8::MAX));
            key.extend_from_slice(trimmed.as_bytes());
        } else {
            let mut buffer = [0_u8; 4];
            for lower in next.to_lowercase() {
                key.extend_from_slice(lower.encode_utf8(&mut buffer).as_bytes());
            }
        }
    }

    key
}

struct Row {
    item: Light,
    key: Vec<u8>,
}

impl Row {
    fn new(item: Light) -> Self {
        Self {
            key: natural_key(&item.name),
            item,
        }
    }
}

fn number_of(item: &Light, key: SortKey) -> i64 {
    match key {
        SortKey::Name => 0,
        SortKey::Modified => item.mtime,
        SortKey::Size => item.size,
    }
}

fn order(left: &Row, right: &Row, resolved: &Resolved<'_>) -> Ordering {
    right
        .item
        .is_dir
        .cmp(&left.item.is_dir)
        .then_with(|| {
            let primary = match resolved.key {
                SortKey::Name => left.key.cmp(&right.key),
                key => number_of(&left.item, key).cmp(&number_of(&right.item, key)),
            };
            if resolved.descending {
                primary.reverse()
            } else {
                primary
            }
        })
        .then_with(|| left.key.cmp(&right.key))
        .then_with(|| left.item.id.cmp(&right.item.id))
}

fn matches(item: &Light, resolved: &Resolved<'_>, now: i64) -> bool {
    resolved.kind.is_none_or(|kind| kind_of(item) == kind)
        && resolved.people.is_none_or(|owner| item.owner_id == owner)
        && resolved
            .window
            .is_none_or(|window| now - item.mtime <= window)
        && (resolved.name.is_empty() || item.name.to_lowercase().contains(&resolved.name))
}

fn decode(after: &str) -> Result<Cursor> {
    URL_SAFE_NO_PAD
        .decode(after)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or_else(|| invalid("the cursor is not valid"))
}

fn encode(item: &Light, key: SortKey) -> String {
    let cursor = Cursor {
        id: item.id,
        is_dir: item.is_dir,
        name: item.name.clone(),
        number: number_of(item, key),
    };

    URL_SAFE_NO_PAD.encode(serde_json::to_vec(&cursor).unwrap_or_default())
}

fn sorted(items: Vec<Light>, query: &PageQuery, now: i64) -> Result<(Vec<Row>, Resolved<'_>)> {
    let resolved = resolve(query)?;
    let mut kept: Vec<Row> = items
        .into_iter()
        .filter(|item| matches(item, &resolved, now))
        .map(Row::new)
        .collect();
    kept.sort_by(|left, right| order(left, right, &resolved));

    Ok((kept, resolved))
}

pub fn filtered(items: Vec<Light>, query: &PageQuery, now: i64) -> Result<Vec<Light>> {
    let (kept, _) = sorted(items, query, now)?;

    Ok(kept.into_iter().map(|row| row.item).collect())
}

pub fn plan(items: Vec<Light>, query: &PageQuery, now: i64) -> Result<Plan> {
    let (kept, resolved) = sorted(items, query, now)?;
    let folders = i64::try_from(kept.iter().filter(|row| row.item.is_dir).count()).unwrap_or(0);
    let total = i64::try_from(kept.len()).unwrap_or(0);
    let start = match query.after.as_deref().filter(|after| !after.is_empty()) {
        None => query
            .start_at
            .and_then(|id| kept.iter().position(|row| row.item.id == id))
            .filter(|position| *position >= resolved.limit)
            .unwrap_or(0),
        Some(after) => {
            let cursor = decode(after)?;
            let mark = Row::new(Light {
                id: cursor.id,
                name: cursor.name,
                is_dir: cursor.is_dir,
                size: if resolved.key == SortKey::Size {
                    cursor.number
                } else {
                    0
                },
                mime: String::new(),
                mtime: if resolved.key == SortKey::Modified {
                    cursor.number
                } else {
                    0
                },
                owner_id: 0,
                owner_name: String::new(),
            });
            kept.partition_point(|row| order(row, &mark, &resolved) != Ordering::Greater)
        }
    };
    let window: Vec<&Row> = kept.iter().skip(start).take(resolved.limit).collect();
    let next = (start + window.len() < kept.len())
        .then(|| window.last().map(|last| encode(&last.item, resolved.key)))
        .flatten();

    Ok(Plan {
        total,
        folders,
        ids: window.iter().map(|row| row.item.id).collect(),
        next,
    })
}
