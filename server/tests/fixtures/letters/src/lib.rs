use acloud::prelude::*;

#[derive(Table)]
pub struct Letter {
    pub id: Id,
    pub subject: String,
    pub recipient: String,
    pub text: String,
    pub copy: Option<String>,
    pub copy_name: Option<String>,
    pub node: Option<String>,
}

#[acloud::view]
struct Letters {
    letters: Vec<Letter>,
}

#[acloud::view]
struct New {}

#[acloud::view]
struct One {
    letter: Letter,
}

#[acloud::pages]
mod screens {
    use acloud::blobs;
    use acloud::pages::{Answer, Presentation, files, invalid, redirect, show};
    use acloud::prelude::*;

    use super::{Letter, Letters, New, NewLetter, One};

    #[data]
    struct Written {
        subject: String,
        recipient: String,
        text: String,
    }

    #[get("/", read_only)]
    fn letters() -> Result<Answer> {
        show(&Letters {
            letters: Letter::query().order_by("subject").all()?,
        })
    }

    #[get("/new", read_only)]
    fn new() -> Result<Answer> {
        show(&New {})
    }

    #[post("/")]
    fn add(input: Json<Written>) -> Result<Answer> {
        if input.subject.trim().is_empty() {
            return Ok(invalid("subject", "a letter needs a subject"));
        }
        let copy = files().into_iter().next();
        if let Some(blob) = &copy {
            blob.keep()?;
        }
        let (copy, copy_name) = copy.map(|blob| (blob.id, blob.name)).unzip();
        let letter = Letter::insert(NewLetter {
            subject: input.subject.clone(),
            recipient: input.recipient.clone(),
            text: input.text.clone(),
            copy,
            copy_name,
            node: None,
        })?;
        Ok(redirect(format!("/{}", letter.id)))
    }

    #[get("/{id}", read_only)]
    fn one(id: Id) -> Result<Answer> {
        let letter = Letter::get(id)?;
        let copy = letter.copy.as_deref().map(blobs::get).transpose()?;
        let page = show(&One { letter })?;
        Ok(match copy {
            Some(blob) => page.file("copy", &blob, Presentation::Download),
            None => page,
        })
    }

    #[post("/{id}/file/{node}")]
    fn take_file(id: Id, node: String) -> Result<Answer> {
        let mut letter = Letter::get(id)?;
        letter.node = Some(node);
        letter.update()?;
        Ok(redirect(format!("/{id}")))
    }
}
