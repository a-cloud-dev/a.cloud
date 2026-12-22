use crate::acloud::platform::{directory, live, search};
use crate::exports::acloud::platform::search_source;
use crate::{Probe, failed, subject};

fn shown_parties(found: Vec<directory::Party>) -> String {
    let shown = found.into_iter().map(|party| {
        let kind = match party.kind {
            directory::PartyKind::User => "user",
            directory::PartyKind::Group => "group",
        };
        format!("{kind}:{}:{}", party.id, party.name)
    });
    shown.collect::<Vec<_>>().join(",")
}

fn party_ref(asked: &str) -> directory::PartyRef {
    let (kind, id) = match asked.strip_prefix("group:") {
        Some(id) => (directory::PartyKind::Group, id),
        None => (directory::PartyKind::User, asked),
    };
    directory::PartyRef {
        kind,
        id: id.to_owned(),
    }
}

pub(crate) fn people(step: &[&str]) -> Option<Result<String, String>> {
    Some(match step {
        ["find", needle, limit] => directory::find(needle, limit.parse().unwrap_or_default())
            .map(shown_parties)
            .map_err(errors!(directory)),
        ["parties", asked @ ..] => {
            let asked: Vec<_> = asked.iter().map(|one| party_ref(one)).collect();
            directory::lookup(&asked)
                .map(shown_parties)
                .map_err(errors!(directory))
        }
        _ => return None,
    })
}

fn entry(id: &str, page: &str, title: &str) -> search::Entry {
    search::Entry {
        id: id.to_owned(),
        about: vec![subject("page", page)],
        title: title.to_owned(),
        text: format!("{title} body"),
        path: format!("/pages/{page}"),
        changed_at: 1_700_000_000_000_000,
    }
}

pub(crate) fn finding(step: &[&str]) -> Option<Result<String, String>> {
    let done = |()| String::new();
    Some(match step {
        ["index", id, page, title] => search::put(&[entry(id, page, title)])
            .map(done)
            .map_err(errors!(search)),
        ["changed", page] => live::changed(&subject("page", page))
            .map(done)
            .map_err(errors!(live)),
        ["unindex", id] => search::remove(&[(*id).to_owned()])
            .map(done)
            .map_err(errors!(search)),
        _ => return None,
    })
}

impl search_source::Guest for Probe {
    fn entries(after: Option<String>, _: u32) -> Result<search_source::EntryPage, String> {
        let (id, next) = match after {
            None => ("first", Some("first".to_owned())),
            Some(_) => ("second", None),
        };
        Ok(search_source::EntryPage {
            entries: vec![entry(id, "p1", &format!("Recovered {id}"))],
            next,
        })
    }
}
