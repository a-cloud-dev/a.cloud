use crate::{FoundEntry, FoundPage, SearchEntry, Sifted};
use acloud_runtime::{Fault, Val};
use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Turn, Wire, calls};
use crate::convert::{
    field, list, malformed, optional, optional_text, record, string, subjects, text,
};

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

fn page(found: FoundPage) -> Val {
    let hits = found.hits.into_iter().map(hit).collect();
    record(vec![
        ("hits", Val::List(hits)),
        ("next", optional(found.next.map(string))),
    ])
}

fn sifted(found: Sifted) -> Val {
    let ids = |ids: Vec<String>| Val::List(ids.into_iter().map(string).collect());
    record(vec![
        ("matching", ids(found.matching)),
        ("not-matching", ids(found.not_matching)),
    ])
}

impl Wire for Vec<SearchEntry> {
    fn read(value: &Val) -> Result<Self, Fault> {
        entries(value)
    }
}

calls! { pub(crate) enum SearchCall {
    "put" => Put { wanted: Vec<SearchEntry> },
    "remove" => Remove { ids: Vec<String> },
    reading "find" => Find { query: String, about: Option<(String, String)>, limit: u32 },
    reading "newest" => Newest {
        query: String,
        about: Option<(String, String)>,
        after: Option<String>,
        limit: u32
    },
    reading "sift" => Sift { query: String, ids: Vec<String> },
} }

pub(crate) struct Search;

#[async_trait]
impl Capability for Search {
    const ABOUT: About = About {
        name: "search",
        wit: include_str!("../../wit/search.wit"),
    };
    type Call = SearchCall;

    async fn call(&self, turn: &mut Turn<'_>, call: SearchCall) -> Answer {
        match call {
            SearchCall::Put { wanted } => {
                turn.transaction.index(&wanted).await?;
                Ok(None)
            }
            SearchCall::Remove { ids } => {
                turn.transaction.unindex(&ids).await?;
                Ok(None)
            }
            SearchCall::Find {
                query,
                about,
                limit,
            } => {
                let hits = turn.transaction.find(&query, about, limit as usize).await?;
                Ok(Some(Val::List(hits.into_iter().map(hit).collect())))
            }
            SearchCall::Newest {
                query,
                about,
                after,
                limit,
            } => {
                let after = after.as_deref();
                let newest = turn
                    .transaction
                    .newest(&query, about, after, limit as usize);
                Ok(Some(page(newest.await?)))
            }
            SearchCall::Sift { query, ids } => {
                let found = turn.transaction.sift(&query, &ids).await?;
                Ok(Some(sifted(found)))
            }
        }
    }
}
