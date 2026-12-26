use acloud_base::{Ask, Cursor, Error, Place, Result};
use acloud_files::{Age, By, Kind, View};

const DEFAULT_LIMIT: u16 = 200;
const MAX_LIMIT: u16 = 500;

#[laravel::query]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    sort: Option<String>,
    dir: Option<String>,
    kind: Option<String>,
    people: Option<i64>,
    modified: Option<String>,
    name: Option<String>,
    pub after: Option<String>,
    limit: Option<usize>,
    pub folder_id: Option<i64>,
    select: Option<i64>,
}

impl Listing {
    pub fn view(&self) -> Result<View> {
        Ok(View {
            sort: Some(by(self.sort.as_deref())?),
            is_descending: is_descending(self.dir.as_deref())?,
            kind: chosen(self.kind.as_deref()).map(kind).transpose()?,
            owner: self.people,
            modified: chosen(self.modified.as_deref()).map(age).transpose()?,
            name: self.name.clone(),
        })
    }

    pub fn ask(&self) -> Ask {
        let from = match (chosen(self.after.as_deref()), self.select) {
            (Some(after), _) => Place::After(Cursor(after.to_owned())),
            (None, Some(id)) => Place::Showing(id),
            (None, None) => Place::Start,
        };
        let limit = self.limit.map_or(DEFAULT_LIMIT, |limit| {
            u16::try_from(limit)
                .unwrap_or(MAX_LIMIT)
                .clamp(1, MAX_LIMIT)
        });
        Ask {
            from,
            limit,
            has_total: true,
        }
    }
}

fn chosen(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.is_empty())
}

fn invalid(reason: &str) -> Error {
    Error::invalid("query", reason)
}

fn by(sort: Option<&str>) -> Result<By> {
    match sort {
        None | Some("name") => Ok(By::Name),
        Some("modified") => Ok(By::Modified),
        Some("size") => Ok(By::Size),
        Some(_) => Err(invalid("sort is name, modified or size")),
    }
}

fn is_descending(dir: Option<&str>) -> Result<bool> {
    match dir {
        None | Some("asc") => Ok(false),
        Some("desc") => Ok(true),
        Some(_) => Err(invalid("dir is asc or desc")),
    }
}

fn age(modified: &str) -> Result<Age> {
    match modified {
        "today" => Ok(Age::Today),
        "week" => Ok(Age::Week),
        "month" => Ok(Age::Month),
        "year" => Ok(Age::Year),
        _ => Err(invalid("modified is today, week, month or year")),
    }
}

fn kind(kind: &str) -> Result<Kind> {
    Ok(match kind {
        "folder" => Kind::Folder,
        "doc" => Kind::Document,
        "sheet" => Kind::Spreadsheet,
        "slides" => Kind::Presentation,
        "pdf" => Kind::Pdf,
        "image" => Kind::Image,
        "video" => Kind::Video,
        "audio" => Kind::Audio,
        "archive" => Kind::Archive,
        _ => return Err(invalid("unknown kind")),
    })
}
