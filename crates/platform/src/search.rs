use acloud_core::capabilities::{PlatformTransaction, SearchEntry};
use acloud_runtime::{Fault, Val};

use crate::convert::{field, list, malformed, optional_text, subjects, text, texts};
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
        _ => Err(malformed()),
    }
}
