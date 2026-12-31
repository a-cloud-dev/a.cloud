use super::ResourceShare;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thing {
    pub kind: String,
    pub id: String,
    pub is_owned: bool,
    pub shares: Vec<ResourceShare>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThingPage {
    pub things: Vec<Thing>,
    pub next: Option<i64>,
}
