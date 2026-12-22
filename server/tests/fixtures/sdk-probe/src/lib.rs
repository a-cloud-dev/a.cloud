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
