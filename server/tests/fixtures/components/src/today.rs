use exports::acloud::page::handler::{Answer, Guest as PageGuest, Page, Visit};
use exports::acloud::shell::contributions::{AgendaEntry, Guest as ShellGuest};

use self::acloud::platform::types::Subject;

wit_bindgen::generate!({
    path: [
        "../../../../crates/platform/wit",
        "../../../../docs/platform-2/interfaces/page.wit",
        "../../../../docs/platform-2/interfaces/shell.wit",
        "wit-today",
    ],
    world: "vendor:today/app@1.0.0",
    generate_all,
});

const HOUR: i64 = 3_600_000_000;

struct Today;

fn entry(title: &str, path: &str, starts_at: Option<i64>) -> AgendaEntry {
    AgendaEntry {
        about: Subject {
            kind: "note".to_owned(),
            id: "1".to_owned(),
        },
        title: title.to_owned(),
        detail: "a detail".to_owned(),
        path: path.to_owned(),
        starts_at,
    }
}

fn day(start: i64, end: i64, limit: u32) -> Vec<AgendaEntry> {
    let span = format!("{start} to {end}");
    let mut found = vec![
        entry("late", "/late", Some(start + 9 * HOUR)),
        entry("early", "/early", Some(start + 8 * HOUR)),
        entry("since yesterday", "/night", Some(start - HOUR)),
        entry(&span, "/", None),
        entry("tomorrow", "/tomorrow", Some(end)),
        entry("elsewhere", "//elsewhere.invalid", None),
        entry("climbs", "/../../admin", None),
        entry(" ", "/unnamed", None),
    ];
    let more = (0..=limit).map(|one| entry(&format!("more {one}"), "/more", Some(start + 10 * HOUR)));
    found.extend(more);
    found
}

impl PageGuest for Today {
    fn handle(_: Visit) -> Answer {
        Answer::Page(Page {
            name: "today".to_owned(),
            props: "{}".to_owned(),
            files: Vec::new(),
            watch: Vec::new(),
        })
    }
}

impl ShellGuest for Today {
    fn badge() -> Result<u32, String> {
        Ok(0)
    }

    fn agenda(start: i64, end: i64, limit: u32) -> Result<Vec<AgendaEntry>, String> {
        if cfg!(feature = "stuck") {
            loop {
                std::hint::black_box(0);
            }
        }
        if cfg!(feature = "refusing") {
            return Err("no day today".to_owned());
        }
        if cfg!(feature = "crashing") {
            panic!("no day today");
        }
        Ok(day(start, end, limit))
    }
}

export!(Today);
