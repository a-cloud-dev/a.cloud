use exports::acloud::page::handler::{Answer, Guest, Page, Visit};

use crate::measured::acloud::platform::types::Subject;
use crate::measured::acloud::platform::{
    authorization, config, files, identity, search, sql, transactions,
};

wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../docs/platform-2/interfaces/page.wit",
        "wit-measured",
    ],
    world: "vendor:measured/measured@1.0.0",
    generate_all,
});

const OWN_STATEMENTS: u32 = 16;
const ITEMS: u32 = 20;
const PAGE: u32 = 200;
const MANY: u32 = 50;
const MUCH_MEMORY: usize = 40 << 20;

struct Measured;

impl Guest for Measured {
    fn handle(visit: Visit) -> Answer {
        let path = visit.path.trim_start_matches('/');
        let (route, argument) = path.split_once('/').unwrap_or((path, ""));
        let done = match route {
            "" => board(),
            "one" => me(),
            "seed" => seed(),
            "find" => find(argument),
            "folder" => walk(argument),
            "given" => given(),
            "many" => many(),
            "work" => work(),
            "until-refused" => until_refused(),
            _ => return Answer::NotFound,
        };
        match done {
            Ok(found) if visit.query == "call" => Answer::Data(found),
            Ok(found) => Answer::Page(Page {
                name: "measured".to_owned(),
                props: format!("{{\"found\":{found}}}"),
                files: Vec::new(),
                watch: Vec::new(),
            }),
            Err(reason) => panic!("{route}: {reason}"),
        }
    }
}

fn said<T, E: std::fmt::Debug>(result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{error:?}"))
}

fn me() -> Result<String, String> {
    said(identity::current()).map(|actor| format!("{:?}", actor.display_name))
}

fn item(id: u32) -> authorization::ResourceRef {
    authorization::ResourceRef {
        owner: "measured".to_owned(),
        kind: "item".to_owned(),
        id: id.to_string(),
    }
}

fn board() -> Result<String, String> {
    let actor = said(identity::current())?;
    said(identity::lookup(&[actor.id]))?;
    said(config::get("greeting"))?;
    said(authorization::accessible("item", "edit", None, ITEMS))?;
    for id in 1..=3 {
        said(authorization::check(&item(id), "edit"))?;
    }
    said(transactions::begin())?;
    said(transactions::commit())?;
    let mut rows = 0;
    for number in 0..OWN_STATEMENTS {
        let wanted = [sql::Value::Int32(i32::try_from(number).unwrap_or_default())];
        let found = said(sql::query(include_str!("../sql/measured_read.sql"), &wanted))?;
        rows += found.rows.len();
    }
    Ok(rows.to_string())
}

fn seed() -> Result<String, String> {
    for id in 1..=ITEMS {
        said(authorization::register("item", &id.to_string()))?;
        said(search::put(&[entry(id, id)]))?;
    }
    Ok(ITEMS.to_string())
}

fn entry(id: u32, of: u32) -> search::Entry {
    search::Entry {
        id: id.to_string(),
        about: vec![Subject {
            kind: "item".to_owned(),
            id: of.to_string(),
        }],
        title: format!("needle {id}"),
        text: "needle".to_owned(),
        path: format!("/{id}"),
        changed_at: 0,
    }
}

fn find(query: &str) -> Result<String, String> {
    said(search::find(query, None, 50)).map(|hits| hits.len().to_string())
}

fn walk(folder: &str) -> Result<String, String> {
    let mut after = None;
    let mut entries = 0;
    loop {
        let page = said(files::children(Some(folder), after.as_deref(), PAGE))?;
        entries += page.entries.len();
        after = page.next;
        if after.is_none() {
            return Ok(entries.to_string());
        }
    }
}

fn given() -> Result<String, String> {
    let mut after = None;
    let mut grants = 0;
    loop {
        let page = said(files::granted(after.as_deref(), PAGE))?;
        grants += page.grants.len();
        after = page.next;
        if after.is_none() {
            return Ok(grants.to_string());
        }
    }
}

fn many() -> Result<String, String> {
    let entries: Vec<search::Entry> = (1..=MANY).map(|number| entry(number, 1)).collect();
    said(search::put(&entries))?;
    said(transactions::begin())?;
    for one in &entries {
        said(search::put(std::slice::from_ref(one)))?;
    }
    said(transactions::commit())?;
    Ok(MANY.to_string())
}

fn until_refused() -> Result<String, String> {
    while authorization::accessible("item", "edit", None, 1).is_ok() {}
    Ok("\"refused\"".to_owned())
}

fn work() -> Result<String, String> {
    let mut held = vec![1_u8; MUCH_MEMORY];
    loop {
        std::hint::black_box(&mut held)[0] ^= 1;
    }
}

export!(Measured);
