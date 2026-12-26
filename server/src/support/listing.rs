use acloud_core::files::paging::PageQuery;

#[laravel::query]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    sort: Option<String>,
    dir: Option<String>,
    kind: Option<String>,
    people: Option<i64>,
    modified: Option<String>,
    name: Option<String>,
    after: Option<String>,
    limit: Option<usize>,
    pub folder_id: Option<i64>,
    select: Option<i64>,
}

impl Listing {
    pub fn page(&self) -> PageQuery {
        PageQuery {
            sort: self.sort.clone(),
            dir: self.dir.clone(),
            kind: self.kind.clone(),
            people: self.people,
            modified: self.modified.clone(),
            name: self.name.clone(),
            after: self.after.clone(),
            limit: self.limit,
            start_at: self.select,
        }
    }
}
