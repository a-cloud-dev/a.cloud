use acloud::prelude::*;

#[derive(Table)]
pub struct Event {
    pub id: Id,
    pub title: String,
    pub text: String,
    pub day: String,
    pub people: String,
    pub about: String,
    pub about_to: String,
    pub file: Option<String>,
}

#[acloud::view]
struct Events {
    events: Vec<Event>,
}

#[acloud::view]
struct New {}

#[acloud::view]
struct Hasty {}

#[acloud::view]
struct HastyOn {}

#[acloud::view]
struct Tidy {}

#[acloud::view]
struct One {
    event: Event,
    linked: Option<String>,
}

#[acloud::pages]
mod screens {
    use acloud::files;
    use acloud::pages::{Answer, invalid, redirect, show};
    use acloud::prelude::*;

    use super::{Event, Events, Hasty, HastyOn, New, NewEvent, One, Tidy};

    #[data]
    struct Planned {
        title: String,
        text: String,
        day: String,
        people: String,
        about: String,
        about_to: String,
        file: Option<String>,
    }

    #[get("/", read_only)]
    fn events() -> Result<Answer> {
        show(&Events {
            events: Event::query().order_by("title").all()?,
        })
    }

    #[get("/new", read_only)]
    fn new() -> Result<Answer> {
        show(&New {})
    }

    #[get("/hasty", read_only)]
    fn hasty() -> Result<Answer> {
        show(&Hasty {})
    }

    #[get("/hasty/on", read_only)]
    fn hasty_on() -> Result<Answer> {
        show(&HastyOn {})
    }

    #[get("/tidy")]
    fn tidy() -> Result<Answer> {
        let passing = Event::insert(NewEvent {
            title: "Tidying".to_owned(),
            text: String::new(),
            day: String::new(),
            people: String::new(),
            about: String::new(),
            about_to: String::new(),
            file: None,
        })?;
        Event::delete(passing.id)?;
        show(&Tidy {})
    }

    #[post("/")]
    fn add(input: Json<Planned>) -> Result<Answer> {
        if input.day.is_empty() {
            return Ok(invalid("day", "an event needs a day"));
        }
        if let Some(file) = &input.file {
            files::get(file)?;
        }
        let event = Event::insert(NewEvent {
            title: input.title.clone(),
            text: input.text.clone(),
            day: input.day.clone(),
            people: input.people.clone(),
            about: input.about.clone(),
            about_to: input.about_to.clone(),
            file: input.file.clone(),
        })?;
        Ok(redirect(format!("/{}", event.id)))
    }

    #[get("/{id}", read_only)]
    fn one(id: Id) -> Result<Answer> {
        let event = Event::get(id)?;
        let linked = event.file.as_deref().map(files::get).transpose()?;
        show(&One {
            event,
            linked: linked.map(|file| file.name),
        })
    }
}
