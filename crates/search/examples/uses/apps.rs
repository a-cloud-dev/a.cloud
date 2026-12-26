use acloud_base::{Db, Result};
use acloud_search::{Body, Doc, Kind, Ref, document, forget, put};

pub struct Entry<'a> {
    pub number: i64,
    pub title: &'a str,
    pub path: &'a str,
    pub text: &'a str,
    pub changed_at: i64,
}

pub async fn index(db: &Db, entries: &[Entry<'_>], gone: &[i64]) -> Result<()> {
    let of = |id| Ref {
        kind: Kind::Plugin,
        id,
    };
    let docs: Vec<Doc> = entries
        .iter()
        .map(|entry| Doc {
            of: of(entry.number),
            title: entry.title.to_owned(),
            path: entry.path.to_owned(),
            author: None,
            modified_at: entry.changed_at,
            places: vec![document(of(entry.number))],
            body: Body::Given(entry.text.to_owned()),
        })
        .collect();
    let gone: Vec<Ref> = gone.iter().copied().map(of).collect();
    let mut tx = db.begin();
    put(&mut tx, &docs).await?;
    forget(&mut tx, &gone).await?;
    tx.commit().await
}
