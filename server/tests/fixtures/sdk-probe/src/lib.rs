use acloud::prelude::*;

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
