use serde::Serialize;

use crate::Kind;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    pub text: String,
    pub marks: Vec<(usize, usize)>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub kind: Kind,
    pub id: i64,
    pub title: String,
    pub path: String,
    pub snippet: Option<Snippet>,
    pub author_id: Option<i64>,
    pub author_name: Option<String>,
    pub modified_at: i64,
    pub score: f64,
    pub target: Target,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub kind: Kind,
    pub hits: Vec<Hit>,
    pub total: usize,
    pub approximate: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KindCount {
    pub kind: Kind,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonCount {
    pub id: i64,
    pub name: String,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DateCount {
    pub label: String,
    pub count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facets {
    pub kinds: Vec<KindCount>,
    pub people: Vec<PersonCount>,
    pub dates: Vec<DateCount>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub groups: Vec<Group>,
    pub facets: Facets,
    pub parsed: Vec<Chip>,
    pub semantic: bool,
    pub reranked: bool,
    pub late: Vec<Kind>,
    pub took_ms: u64,
    pub next_offset: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chip {
    pub operator: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    pub path: String,
    pub target: Target,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Target {
    None,
    File { parent: Option<i64>, folder: bool },
}
