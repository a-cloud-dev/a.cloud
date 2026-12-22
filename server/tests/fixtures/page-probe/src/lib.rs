use acloud::prelude::*;

#[acloud::resource("view")]
#[derive(Table)]
pub struct Note {
    pub id: Id,
    pub title: String,
}

#[acloud::view]
struct Notes {
    notes: Vec<Note>,
}

#[acloud::view]
struct One {
    note: Note,
}

#[acloud::pages]
mod screens {
    use acloud::pages::{Answer, invalid, redirect, show};
    use acloud::prelude::*;

    use super::{NewNote, Note, Notes, One};

    #[get("/", read_only)]
    fn notes() -> Result<Answer> {
        show(&Notes {
            notes: Note::query().allowed_to("view")?.order_by("title").all()?,
        })
    }

    #[post("/")]
    fn add(input: Json<NewNote>) -> Result<Answer> {
        if input.title.trim().is_empty() {
            return Ok(invalid("title", "a note needs a title"));
        }
        let note = Note::insert(input)?;
        Note::item(note.id).register()?;
        Ok(redirect("/"))
    }

    #[get("/{id}", read_only)]
    fn one(id: Id) -> Result<Answer> {
        Note::item(id).require("view")?;
        show(&One {
            note: Note::get(id)?,
        })
    }
}
