use acloud::prelude::*;

#[acloud::resource("view", "edit", "share", live(read = "view", write = "edit"))]
#[derive(Table)]
pub struct Note {
    pub id: Id,
    pub title: String,
    pub picture: Option<String>,
}

#[acloud::view]
struct Notes {
    notes: Vec<Note>,
}

#[acloud::view]
struct One {
    note: Note,
}

#[acloud::view]
struct Pictured {
    file: String,
    version: String,
}

#[acloud::view]
struct Kept {}

#[acloud::pages]
mod screens {
    use acloud::Subject;
    use acloud::blobs::{self, Blob};
    use acloud::live;
    use acloud::pages::{Answer, Presentation, data, files, invalid, redirect, show};
    use acloud::prelude::*;
    use acloud::sharing::Grantee;

    use super::{Kept, NewNote, Note, Notes, One, Pictured};

    #[get("/", read_only)]
    fn notes() -> Result<Answer> {
        let notes = show(&Notes {
            notes: Note::query().allowed_to("view")?.order_by("title").all()?,
        })?;
        Ok(notes.watch(Subject::new("list", "notes"), &["notes"]))
    }

    #[post("/")]
    fn add(input: Json<NewNote>) -> Result<Answer> {
        if input.title.trim().is_empty() {
            return Ok(invalid("title", "a note needs a title"));
        }
        let note = Note::insert(NewNote {
            title: input.title.clone(),
            picture: None,
        })?;
        Note::item(note.id).register()?;
        live::changed(Subject::new("list", "notes"))?;
        Ok(redirect("/"))
    }

    #[get("/stamp")]
    fn stamp() -> Result<Answer> {
        let note = Note::insert(NewNote {
            title: "stamped".to_owned(),
            picture: None,
        })?;
        Note::item(note.id).register()?;
        data(&note.id)
    }

    #[get("/count", read_only)]
    fn count() -> Result<Answer> {
        data(&Note::query().allowed_to("view")?.all()?.len())
    }

    #[get("/pictured/{file}/{version}", read_only)]
    fn pictured(file: String, version: String) -> Result<Answer> {
        show(&Pictured { file, version })
    }

    #[get("/kept", read_only)]
    fn kept() -> Result<Answer> {
        show(&Kept {})
    }

    #[get("/{id}", read_only)]
    fn one(id: Id) -> Result<Answer> {
        Note::item(id).require("view")?;
        let note = Note::get(id)?;
        let picture = note.picture.as_deref().map(blobs::get).transpose()?;
        let page = show(&One { note })?;
        Ok(match picture {
            Some(blob) => page.file("picture", &blob, Presentation::Inline),
            None => page,
        })
    }

    #[post("/{id}/readers/{person}")]
    fn let_write(id: Id, person: String) -> Result<Answer> {
        Note::item(id).require("share")?;
        Note::item(id).share(&Grantee::User(person), &["view", "edit"])?;
        Ok(redirect(format!("/{id}")))
    }

    #[post("/{id}/readers/{person}/only")]
    fn only_read(id: Id, person: String) -> Result<Answer> {
        Note::item(id).require("share")?;
        Note::item(id).share(&Grantee::User(person), &["view"])?;
        Ok(redirect(format!("/{id}")))
    }

    #[post("/{id}/picture")]
    fn attach(id: Id) -> Result<Answer> {
        Note::item(id).require("view")?;
        let Some(blob) = files().into_iter().next() else {
            return Ok(invalid("picture", "choose a picture"));
        };
        Blob::keep(&blob)?;
        let mut note = Note::get(id)?;
        note.picture = Some(blob.id);
        note.update()?;
        Ok(redirect(format!("/{id}")))
    }
}
