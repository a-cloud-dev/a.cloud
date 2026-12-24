use sqlx::FromRow;

use super::locator::{Place, locate};
use super::store::NewDoc;
use super::{Kind, Search};
use crate::Result;
use crate::collections::vcard;

const MAX_BODY: usize = 8192;

#[derive(FromRow)]
struct ObjectRow {
    collection_id: i64,
    data: String,
    search_text: String,
    modified_at: i64,
    owner_id: i64,
    collection_name: String,
}

fn contact_text(row: &ObjectRow) -> (String, String) {
    let title = vcard::values_of(&row.data, "FN")
        .into_iter()
        .next()
        .unwrap_or_default();
    (title, row.search_text.clone())
}

impl Search {
    pub(super) async fn index_contact(&self, id: i64) -> Result<()> {
        let row: Option<ObjectRow> = sqlx::query_as(
            "SELECT o.collection_id, o.data, o.search_text, o.modified_at,
                    c.owner_id, c.display_name AS collection_name
             FROM dav_objects o JOIN dav_collections c ON c.id = o.collection_id WHERE o.id = $1",
        )
        .bind(id)
        .fetch_optional(&self.db)
        .await?;
        let Some(row) = row else {
            return self.drop_doc(Kind::Contact, id).await;
        };
        let (title, mut body) = contact_text(&row);
        body.truncate(body.floor_char_boundary(MAX_BODY));
        let locators = vec![locate(Place::Collection, row.collection_id)];
        let doc_id = self
            .store_doc(&NewDoc {
                kind: Kind::Contact,
                ref_id: id,
                title,
                path: row.collection_name,
                author_id: Some(row.owner_id),
                modified_at: row.modified_at,
                locators: locators.clone(),
            })
            .await?;
        self.store_chunks(doc_id, Kind::Contact, &locators, &[body])
            .await
    }
}
