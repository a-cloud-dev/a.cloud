use acloud_core::capabilities::{FoundEntry, PlatformTransaction, SearchEntry};
use acloud_runtime::{Fault, Val};

use crate::convert::{
    field, list, malformed, optional_text, record, string, subject, subjects, text, texts,
};
use crate::fault;

fn entry(value: &Val) -> Result<SearchEntry, Fault> {
    let changed_at = match field(value, "changed-at")? {
        Val::S64(micros) => *micros,
        _ => return Err(malformed()),
    };
    Ok(SearchEntry {
        id: text(field(value, "id")?)?.to_owned(),
        about: subjects(field(value, "about")?)?,
        title: text(field(value, "title")?)?.to_owned(),
        text: text(field(value, "text")?)?.to_owned(),
        path: text(field(value, "path")?)?.to_owned(),
        changed_at,
    })
}

fn entries(value: &Val) -> Result<Vec<SearchEntry>, Fault> {
    list(value)?.iter().map(entry).collect()
}

pub fn entry_page(value: &Val) -> Result<(Vec<SearchEntry>, Option<String>), Fault> {
    let next = optional_text(field(value, "next")?)?.map(str::to_owned);
    Ok((entries(field(value, "entries")?)?, next))
}

fn about(value: &Val) -> Result<Option<(String, String)>, Fault> {
    match value {
        Val::Option(Some(one)) => subject(one).map(Some),
        Val::Option(None) => Ok(None),
        _ => Err(malformed()),
    }
}

fn hit(found: FoundEntry) -> Val {
    let about = found
        .about
        .into_iter()
        .map(|(kind, id)| record(vec![("kind", string(kind)), ("id", string(id))]))
        .collect();
    record(vec![
        ("id", string(found.id)),
        ("about", Val::List(about)),
        ("title", string(found.title)),
        ("snippet", string(found.snippet)),
        ("path", string(found.path)),
        ("changed-at", Val::S64(found.changed_at)),
    ])
}

pub(crate) async fn call(
    transaction: &mut PlatformTransaction,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("put", [wanted]) => transaction
            .index(&entries(wanted)?)
            .await
            .map(|()| None)
            .map_err(fault),
        ("remove", [ids]) => transaction
            .unindex(&texts(ids)?)
            .await
            .map(|()| None)
            .map_err(fault),
        ("find", [query, wanted, Val::U32(limit)]) => transaction
            .find(text(query)?, about(wanted)?, *limit as usize)
            .await
            .map(|hits| Some(Val::List(hits.into_iter().map(hit).collect())))
            .map_err(fault),
        _ => Err(malformed()),
    }
}
