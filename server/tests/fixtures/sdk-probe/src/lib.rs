use acloud::prelude::*;

#[derive(Table)]
pub struct Note {
    pub id: Id,
    pub title: String,
    pub done: bool,
}

#[get("/notes", read_only)]
fn list(page: Page) -> Result<Json<Vec<Note>>> {
    Note::query().order_by("title").page(page).json()
}

#[post("/notes")]
fn create(input: Json<NewNote>) -> Result<Json<Note>> {
    let note = Note::insert(input)?;
    log::info!("a note was added");
    Ok(Json(note))
}

#[get("/whoami", read_only)]
fn whoami() -> Result<Json<String>> {
    Ok(Json(me()?.name))
}
