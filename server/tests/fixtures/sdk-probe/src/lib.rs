use acloud::prelude::*;
use acloud::{blobs, directory, live, notifications, search};

#[acloud::resource("view")]
#[derive(Table)]
pub struct Note {
    pub id: Id,
    pub title: String,
    pub done: bool,
}

#[doc = "A note was added."]
#[event]
pub const NOTE_ADDED: Event<Note>;

#[get("/notes", read_only)]
fn list(page: Page) -> Result<Json<Vec<Note>>> {
    Note::query().order_by("title").page(page).json()
}

#[post("/notes")]
fn create(input: Json<NewNote>) -> Result<Json<Note>> {
    let note = Note::insert(input)?;
    log::info!("a note was added");
    NOTE_ADDED.publish(&note)?;
    Ok(Json(note))
}

#[get("/whoami", read_only)]
fn whoami() -> Result<Json<String>> {
    Ok(Json(me()?.name))
}

#[data]
struct Followed {
    note: Id,
}

#[acloud::jobs]
mod work {
    use acloud::prelude::*;

    use super::{Followed, NewNote, Note};

    #[job]
    fn follow(followed: Followed) -> Result<()> {
        let note = Note::get(followed.note)?;
        Note::insert(NewNote {
            title: format!("followed {}", note.title),
            done: false,
        })
        .map(|_| ())
    }
}

#[acloud::events]
mod heard {
    use acloud::prelude::*;

    use super::{Followed, NOTE_ADDED, work};

    #[on(NOTE_ADDED)]
    fn note_added(note: Id) -> Result<()> {
        work::FOLLOW.enqueue(&Followed { note })
    }
}

#[post("/spill")]
fn spill() -> Result<()> {
    let note = |title: &str| {
        Note::insert(NewNote {
            title: title.to_owned(),
            done: false,
        })
    };
    note("before the spill")?;
    let too_large: Result<Vec<(String,)>> = acloud::db::statement(
        "WITH RECURSIVE n AS (SELECT CAST('x' AS text) AS v, 0 AS i
         UNION ALL SELECT v || v, i + 1 FROM n WHERE i < 22) SELECT v FROM n WHERE i = 22",
    )
    .rows();
    if too_large.is_ok() {
        return Err(Error::internal("the read was meant to be too large"));
    }
    let _ = note("after the spill");
    Ok(())
}

fn entry(note: &Note) -> search::Entry {
    search::Entry {
        id: note.id.to_string(),
        about: vec![(&Note::item(note.id)).into()],
        title: note.title.clone(),
        text: String::new(),
        path: "/notes".to_owned(),
        changed_at: Timestamp::now(),
    }
}

#[post("/announce/{to}")]
fn announce(to: String, input: Json<NewNote>) -> Result<Json<String>> {
    let found = directory::find(&to, 1)?;
    let party = found
        .first()
        .ok_or_else(|| Error::invalid("nobody found"))?;
    let note = Note::insert(input)?;
    let item = Note::item(note.id);
    item.register()?;
    item.share(&party.grantee(), &["view"])?;
    live::changed(&item)?;
    search::put(&[entry(&note)])?;
    notifications::Notification::new("announced", &item, "/notes")
        .argument("title", note.title.clone())
        .send(std::slice::from_ref(&party.id))?;
    let copy = blobs::store("note.txt", "text/plain", note.title.as_bytes())?;
    copy.keep()?;
    Ok(Json(copy.id))
}

#[get("/copies/{id}", read_only)]
fn copy(id: String) -> Result<Json<String>> {
    let bytes = blobs::get(&id)?.bytes()?;
    String::from_utf8(bytes).map(Json).map_err(Error::internal)
}

#[acloud::search_source]
fn everything(after: Option<String>, limit: u32) -> Result<search::Batch> {
    let from: i64 = after.and_then(|id| id.parse().ok()).unwrap_or(0);
    let notes = Note::query()
        .filter(Note::ID.gt(from))
        .order_by(Note::ID)
        .page(Page { offset: 0, limit })
        .all()?;
    Ok(search::Batch {
        next: notes.last().map(|note| note.id.to_string()),
        entries: notes.iter().map(entry).collect(),
    })
}
