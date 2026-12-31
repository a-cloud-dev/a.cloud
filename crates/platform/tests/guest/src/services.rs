use crate::acloud::platform::{authorization, blobs, directory, live, search, types};
use crate::exports::acloud::platform::search_source;
use crate::{Probe, failed, subject};

pub(crate) fn named(page: &str) -> types::Subject {
    let (kind, id) = page.split_once('/').unwrap_or(("page", page));
    subject(kind, id)
}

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

fn each<T>(found: Vec<Option<T>>, shown: impl Fn(T) -> String) -> String {
    let shown = found
        .into_iter()
        .map(|one| one.map_or_else(|| "none".to_owned(), &shown));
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
        ["members", group, after, limit] => {
            let after = Some(*after).filter(|after| !after.is_empty());
            directory::members(group, after, limit.parse().unwrap_or_default())
                .map(shown_parties)
                .map_err(errors!(directory))
        }
        ["accounts", asked @ ..] => {
            let asked: Vec<_> = asked.iter().map(|one| (*one).to_owned()).collect();
            directory::accounts(&asked)
                .map(|found| each(found, |name| name))
                .map_err(errors!(directory))
        }
        ["time-zones", asked @ ..] => {
            let asked: Vec<_> = asked.iter().map(|one| (*one).to_owned()).collect();
            directory::time_zones(&asked)
                .map(|found| each(found, |zone| zone))
                .map_err(errors!(directory))
        }
        ["by-address", asked @ ..] => {
            let asked: Vec<_> = asked.iter().map(|one| (*one).to_owned()).collect();
            directory::by_address(&asked)
                .map(|found| each(found, |party| shown_parties(vec![party])))
                .map_err(errors!(directory))
        }
        _ => return None,
    })
}

fn entry(id: &str, page: &str, title: &str) -> search::Entry {
    changed(id, page, title, 1_700_000_000)
}

fn changed(id: &str, page: &str, title: &str, second: i64) -> search::Entry {
    search::Entry {
        id: id.to_owned(),
        about: page.split('+').map(named).collect(),
        title: title.to_owned(),
        text: format!("{title} body"),
        path: format!("/pages/{page}"),
        changed_at: second * 1_000_000,
    }
}

pub(crate) fn finding(step: &[&str]) -> Option<Result<String, String>> {
    let done = |()| String::new();
    Some(match step {
        ["index", id, page, title] => search::put(&[entry(id, page, title)])
            .map(done)
            .map_err(errors!(search)),
        ["index-at", second, id, page, title] => {
            let second = second.parse().unwrap_or_default();
            search::put(&[changed(id, page, title, second)])
                .map(done)
                .map_err(errors!(search))
        }
        ["changed", page] => live::changed(&subject("page", page))
            .map(done)
            .map_err(errors!(live)),
        ["tell", name, text] => live::tell(name, text).map(done).map_err(errors!(live)),
        ["mine", owner, kind, id] => mine(owner, kind, id),
        ["guard", list, page] => guard(list, page),
        ["seek", query, limit] => find(query, None, limit),
        ["seek", query, limit, page] => find(query, Some(subject("page", page)), limit),
        ["newest", query, after, limit] => newest(query, None, after, limit),
        ["newest", query, after, limit, page] => {
            newest(query, Some(subject("page", page)), after, limit)
        }
        ["sift", query, ids @ ..] => sift(query, ids),
        ["read-live", page] => live::read(&subject("page", page))
            .map(|found| {
                let text = found.snapshot.unwrap_or_default();
                let by = found.snapshot_by.unwrap_or_default();
                format!("{}:{}:{text}:{by}", found.version, found.snapshot_version)
            })
            .map_err(errors!(live)),
        ["seed", page, text] => seed(page, text),
        ["seed-large", page, size, letter] => seed_large(page, size, letter),
        ["seed-blob", page, id] => seed_blob(page, id),
        ["read-large", page] => read_large(page),
        ["revert", page] => live::revert(&subject("page", page))
            .map(|done| done.to_string())
            .map_err(errors!(live)),
        ["clear", page] => live::clear(&subject("page", page))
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

pub(crate) fn shown_blob(found: types::Blob) -> String {
    format!(
        "{} {} {} {}",
        found.id, found.name, found.media_type, found.size
    )
}

thread_local! {
    static LAST: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

pub(crate) fn last() -> String {
    LAST.with_borrow(Clone::clone)
}

pub(crate) fn remember(id: &str) {
    LAST.with_borrow_mut(|last| id.clone_into(last));
}

const PIECE: usize = 256 * 1024;

fn seed(page: &str, state: &str) -> Result<String, String> {
    let held = |error: blobs::Error| format!("{error:?}");
    let upload = blobs::Upload::create("state", "text/plain").map_err(held)?;
    for chunk in state.as_bytes().chunks(PIECE) {
        upload.write(chunk).map_err(held)?;
    }
    let found = blobs::Upload::finish(upload).map_err(held)?;
    seed_blob(page, &found.id)
}

fn seed_blob(page: &str, id: &str) -> Result<String, String> {
    live::seed(&subject("page", page), id)
        .map(|done| done.to_string())
        .map_err(errors!(live))
}

fn seed_large(page: &str, size: &str, letter: &str) -> Result<String, String> {
    seed(page, &letter.repeat(size.parse().unwrap_or_default()))
}

fn read_large(page: &str) -> Result<String, String> {
    let found = live::read(&subject("page", page)).map_err(errors!(live))?;
    let inline = found.snapshot.is_some();
    let mut state = found.snapshot.unwrap_or_default().into_bytes();
    if let Some(large) = found.large {
        while (state.len() as u64) < large.size {
            let piece = blobs::read(&large.id, state.len() as u64, PIECE as u32)
                .map_err(|error| format!("{error:?}"))?;
            if piece.is_empty() {
                break;
            }
            state.extend(piece);
        }
    }
    let first = state.first().map(|byte| char::from(*byte)).unwrap_or('-');
    let is_uniform = state.iter().all(|byte| Some(byte) == state.first());
    Ok(format!("{} {first} {is_uniform} {inline}", state.len()))
}

fn upload(name: &str, chunks: &[&str]) -> Result<String, blobs::Error> {
    let upload = blobs::Upload::create(name, "text/plain")?;
    for chunk in chunks {
        upload.write(chunk.as_bytes())?;
    }
    let found = blobs::Upload::finish(upload)?;
    LAST.with_borrow_mut(|last| last.clone_from(&found.id));
    Ok(shown_blob(found))
}

const WHOLE_PIECE: usize = 1024 * 1024 - 64;

fn fill(pieces: usize) -> Result<String, blobs::Error> {
    let upload = blobs::Upload::create("large", "application/octet-stream")?;
    let piece = vec![7; WHOLE_PIECE];
    for _ in 0..pieces {
        upload.write(&piece)?;
    }
    let found = blobs::Upload::finish(upload)?;
    LAST.with_borrow_mut(|last| last.clone_from(&found.id));
    Ok(found.size.to_string())
}

fn drain() -> Result<String, blobs::Error> {
    let id = LAST.with_borrow(Clone::clone);
    let mut at = 0;
    loop {
        let piece = blobs::read(&id, at, WHOLE_PIECE as u32)?;
        if piece.is_empty() {
            return Ok(at.to_string());
        }
        at += piece.len() as u64;
    }
}

pub(crate) fn storing(step: &[&str]) -> Option<Result<String, String>> {
    let done = |()| String::new();
    Some(match step {
        ["fill", pieces] => fill(pieces.parse().unwrap_or_default()).map_err(errors!(blobs)),
        ["drain"] => drain().map_err(errors!(blobs)),
        ["upload", name, chunks @ ..] => upload(name, chunks).map_err(errors!(blobs)),
        ["blob", id] => blobs::get(id).map(shown_blob).map_err(errors!(blobs)),
        ["read", id, offset, length] => blobs::read(
            id,
            offset.parse().unwrap_or_default(),
            length.parse().unwrap_or_default(),
        )
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(errors!(blobs)),
        ["keep-last"] => LAST
            .with_borrow(|last| blobs::keep(last))
            .map(done)
            .map_err(errors!(blobs)),
        ["remember", id] => {
            remember(id);
            Ok(String::new())
        }
        ["keep", id] => blobs::keep(id).map(done).map_err(errors!(blobs)),
        ["release", id] => blobs::release(id).map(done).map_err(errors!(blobs)),
        _ => return None,
    })
}

fn guard(list: &str, page: &str) -> Result<String, String> {
    let needed = live::Right {
        about: subject("page", page),
        action: "read".to_owned(),
    };
    live::guard(&subject("list", list), &[vec![needed]], &[])
        .map(|()| String::new())
        .map_err(errors!(live))
}

fn find(query: &str, about: Option<types::Subject>, limit: &str) -> Result<String, String> {
    let shown =
        |hit: search::Hit| format!("{} {} [{}] {}", hit.id, hit.title, hit.snippet, hit.path);
    search::find(query, about.as_ref(), limit.parse().unwrap_or_default())
        .map(|hits| hits.into_iter().map(shown).collect::<Vec<_>>().join(";"))
        .map_err(errors!(search))
}

fn newest(
    query: &str,
    about: Option<types::Subject>,
    after: &str,
    limit: &str,
) -> Result<String, String> {
    let after = Some(after).filter(|after| !after.is_empty());
    let limit = limit.parse().unwrap_or_default();
    let page = search::newest(query, about.as_ref(), after, limit).map_err(errors!(search))?;
    let shown = |hit: search::Hit| {
        let second = hit.changed_at / 1_000_000;
        format!("{} {} [{}] {second}", hit.id, hit.title, hit.snippet)
    };
    let hits: Vec<_> = page.hits.into_iter().map(shown).collect();
    Ok(format!(
        "{}|{}",
        hits.join(";"),
        page.next.unwrap_or_default()
    ))
}

fn sift(query: &str, ids: &[&str]) -> Result<String, String> {
    let ids: Vec<String> = ids.iter().map(|id| (*id).to_owned()).collect();
    let found = search::sift(query, &ids).map_err(errors!(search))?;
    let shown = |mut ids: Vec<String>| {
        ids.sort();
        ids.join(",")
    };
    Ok(format!(
        "{}|{}",
        shown(found.matching),
        shown(found.not_matching)
    ))
}

fn mine(owner: &str, kind: &str, id: &str) -> Result<String, String> {
    let target = authorization::ResourceRef {
        owner: owner.to_owned(),
        kind: kind.to_owned(),
        id: id.to_owned(),
    };
    authorization::my_actions(&target)
        .map(|held| held.join(","))
        .map_err(errors!(authorization))
}
