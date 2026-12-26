use std::cmp::{Ordering, Reverse};

use acloud_base::secret::unix_now;
use acloud_base::{Ask, Cursor, Error, Place, Result};

use super::{Age, By, Kind, View};
use crate::Entry;

const DAY: i64 = 86_400;

#[derive(Clone, Debug, sqlx::FromRow)]
pub(super) struct Light {
    pub id: i64,
    pub name: String,
    pub is_dir: bool,
    pub size: i64,
    pub mime: String,
    pub mtime: i64,
    pub owner_id: i64,
}

impl From<&Entry> for Light {
    fn from(entry: &Entry) -> Self {
        Self {
            id: entry.node.id,
            name: entry.name.clone(),
            is_dir: entry.node.is_dir,
            size: entry.node.size,
            mime: entry.node.mime.clone(),
            mtime: entry.node.mtime,
            owner_id: entry.node.owner_id,
        }
    }
}

#[derive(Debug)]
pub(super) struct Cut {
    pub ids: Vec<i64>,
    pub next: Option<Cursor>,
    pub total: usize,
}

struct Rank {
    is_dir: Reverse<bool>,
    number: i64,
    name: Vec<u8>,
    id: i64,
}

impl Rank {
    fn of(item: &Light, by: By) -> Self {
        Self {
            is_dir: Reverse(item.is_dir),
            number: match by {
                By::Name => 0,
                By::Modified => item.mtime,
                By::Size => item.size,
            },
            name: natural_key(&item.name),
            id: item.id,
        }
    }

    fn cmp(&self, other: &Self, view: &View) -> Ordering {
        let wanted = match by_of(view) {
            By::Name => self.name.cmp(&other.name),
            By::Modified | By::Size => self.number.cmp(&other.number),
        };
        self.is_dir
            .cmp(&other.is_dir)
            .then(if view.is_descending {
                wanted.reverse()
            } else {
                wanted
            })
            .then_with(|| self.name.cmp(&other.name))
            .then_with(|| self.id.cmp(&other.id))
    }
}

fn by_of(view: &View) -> By {
    view.sort.unwrap_or(By::Name)
}

pub(super) fn sorted(items: Vec<Light>, view: &View) -> Vec<Light> {
    let now = unix_now();
    let name = view.name.as_deref().unwrap_or_default().trim();
    let name = name.to_lowercase();
    let mut ranked: Vec<(Rank, Light)> = items
        .into_iter()
        .filter(|item| is_wanted(item, view, now) && item.name.to_lowercase().contains(&name))
        .map(|item| (Rank::of(&item, by_of(view)), item))
        .collect();
    ranked.sort_by(|(left, _), (right, _)| left.cmp(right, view));
    ranked.into_iter().map(|(_, item)| item).collect()
}

pub(super) fn cut(items: Vec<Light>, view: &View, ask: &Ask) -> Result<Cut> {
    let kept = sorted(items, view);
    let limit = usize::from(ask.limit.max(1));
    let start = match &ask.from {
        Place::Start => 0,
        Place::Showing(id) => kept
            .iter()
            .position(|item| item.id == *id)
            .filter(|position| *position >= limit)
            .unwrap_or(0),
        Place::After(cursor) => {
            let mark = Rank::of(&decoded(cursor)?, by_of(view));
            kept.partition_point(|item| {
                Rank::of(item, by_of(view)).cmp(&mark, view) != Ordering::Greater
            })
        }
    };
    let shown: Vec<&Light> = kept.iter().skip(start).take(limit).collect();
    let has_more = start + shown.len() < kept.len();
    Ok(Cut {
        ids: shown.iter().map(|item| item.id).collect(),
        next: shown.last().filter(|_| has_more).map(|last| encoded(last)),
        total: kept.len(),
    })
}

fn encoded(item: &Light) -> Cursor {
    let Light {
        id,
        is_dir,
        mtime,
        size,
        name,
        ..
    } = item;
    Cursor(format!("{id}:{is_dir}:{mtime}:{size}:{name}"))
}

fn decoded(cursor: &Cursor) -> Result<Light> {
    let mut parts = cursor.0.splitn(5, ':');
    let mut next = || parts.next().ok_or_else(broken_cursor);
    Ok(Light {
        id: next()?.parse().map_err(|_| broken_cursor())?,
        is_dir: next()?.parse().map_err(|_| broken_cursor())?,
        mtime: next()?.parse().map_err(|_| broken_cursor())?,
        size: next()?.parse().map_err(|_| broken_cursor())?,
        name: next()?.to_owned(),
        mime: String::new(),
        owner_id: 0,
    })
}

pub(super) fn broken_cursor() -> Error {
    Error::invalid("query", "the cursor is not valid")
}

fn is_wanted(item: &Light, view: &View, now: i64) -> bool {
    view.kind.is_none_or(|kind| kind_of(item) == Some(kind))
        && view.owner.is_none_or(|owner| item.owner_id == owner)
        && view
            .modified
            .is_none_or(|age| now - item.mtime <= seconds(age))
}

const fn seconds(age: Age) -> i64 {
    match age {
        Age::Today => DAY,
        Age::Week => 7 * DAY,
        Age::Month => 30 * DAY,
        Age::Year => 365 * DAY,
    }
}

fn kind_of(item: &Light) -> Option<Kind> {
    if item.is_dir {
        return Some(Kind::Folder);
    }
    match item.mime.split_once('/') {
        Some(("image", _)) => Some(Kind::Image),
        Some(("video", _)) => Some(Kind::Video),
        Some(("audio", _)) => Some(Kind::Audio),
        Some(("application", "pdf")) => Some(Kind::Pdf),
        Some(("text", _)) => extension_kind(&item.name).or(Some(Kind::Document)),
        _ => extension_kind(&item.name),
    }
}

fn extension_kind(name: &str) -> Option<Kind> {
    let (_, extension) = name.rsplit_once('.').filter(|(stem, _)| !stem.is_empty())?;
    Some(match extension.to_lowercase().as_str() {
        "pdf" => Kind::Pdf,
        "doc" | "docx" | "odt" | "rtf" | "txt" | "md" | "log" => Kind::Document,
        "xls" | "xlsx" | "ods" | "csv" => Kind::Spreadsheet,
        "ppt" | "pptx" | "odp" => Kind::Presentation,
        "zip" | "gz" | "tar" | "7z" | "rar" => Kind::Archive,
        _ => return None,
    })
}

fn natural_key(name: &str) -> Vec<u8> {
    let mut key = Vec::with_capacity(name.len() + 4);
    let mut chars = name.chars().peekable();
    while let Some(next) = chars.next() {
        if next.is_ascii_digit() {
            let mut digits = String::from(next);
            while let Some(more) = chars.next_if(char::is_ascii_digit) {
                digits.push(more);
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

#[cfg(test)]
mod tests {
    use acloud_base::{Ask, Cursor, Place};

    use super::{By, Cut, Kind, Light, View, cut, kind_of};

    fn item(id: i64, name: &str, is_dir: bool, size: i64) -> Light {
        Light {
            id,
            name: name.to_owned(),
            is_dir,
            size,
            mime: String::new(),
            mtime: 0,
            owner_id: 1,
        }
    }

    fn items() -> Vec<Light> {
        vec![
            item(1, "file 10.txt", false, 1),
            item(2, "File 9.txt", false, 3),
            item(3, "b", true, 9),
            item(4, "a: c.txt", false, 2),
        ]
    }

    fn from(place: Place, view: &View) -> Cut {
        let ask = Ask {
            from: place,
            ..Ask::first(2)
        };
        cut(items(), view, &ask).unwrap()
    }

    #[test]
    fn folders_come_first_and_numbers_count_as_numbers() {
        let view = View {
            sort: Some(By::Name),
            ..View::default()
        };
        let first = from(Place::Start, &view);
        assert_eq!((first.ids, first.total), (vec![3, 4], 4));
        let second = from(Place::After(first.next.unwrap()), &view);
        assert_eq!((second.ids, second.next), (vec![2, 1], None));
        assert_eq!(from(Place::Showing(1), &view).ids, [1]);
    }

    #[test]
    fn a_falling_order_keeps_folders_in_front() {
        let view = View {
            sort: Some(By::Size),
            is_descending: true,
            ..View::default()
        };
        assert_eq!(from(Place::Start, &view).ids, [3, 2]);
    }

    #[test]
    fn a_broken_cursor_is_refused() {
        for text in ["", "1:true", "x:true:0:0:a"] {
            let ask = Ask {
                from: Place::After(Cursor(text.to_owned())),
                ..Ask::first(2)
            };
            assert!(cut(items(), &View::default(), &ask).is_err(), "{text}");
        }
    }

    #[test]
    fn a_kind_comes_from_the_media_type_and_then_from_the_name() {
        let of = |name: &str, mime: &str| {
            kind_of(&Light {
                mime: mime.to_owned(),
                ..item(1, name, false, 0)
            })
        };
        assert_eq!(of("a.bin", "image/png"), Some(Kind::Image));
        assert_eq!(of("a.csv", "text/csv"), Some(Kind::Spreadsheet));
        assert_eq!(of("a", "text/plain"), Some(Kind::Document));
        assert_eq!(of(".zip", "application/zip"), None);
    }
}
