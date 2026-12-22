use sqlx::FromRow;

use super::locator::{Place, locate};
use super::store::NewDoc;
use super::{Kind, Search};
use crate::Result;
use crate::collections::vcard;
use acloud_ical::Node;

const MAX_BODY: usize = 8192;

#[derive(FromRow)]
struct ObjectRow {
    collection_id: i64,
    component: String,
    data: String,
    search_text: String,
    class: String,
    modified_at: i64,
    owner_id: i64,
    collection_name: String,
}

fn event_node(root: &Node) -> Option<&Node> {
    root.nodes().find(|node| node.name == "VEVENT")
}

fn event_text(data: &str) -> (String, String) {
    let Ok(root) = acloud_ical::parse(data) else {
        return (String::new(), String::new());
    };
    let Some(event) = event_node(&root) else {
        return (String::new(), String::new());
    };
    let title = event.text("SUMMARY").unwrap_or_default();
    let mut parts = vec![title.clone()];
    parts.extend(event.text("LOCATION"));
    parts.extend(event.text("DESCRIPTION"));
    for person in event.all("ATTENDEE").chain(event.all("ORGANIZER")) {
        parts.extend(person.param("CN").map(str::to_owned));
    }
    (title, parts.join("\n\n"))
}

fn contact_text(row: &ObjectRow) -> (String, String) {
    let title = vcard::values_of(&row.data, "FN")
        .into_iter()
        .next()
        .unwrap_or_default();
    (title, row.search_text.clone())
}

impl Search {
    pub(super) async fn index_object(&self, id: i64, kind: Kind) -> Result<()> {
        let row: Option<ObjectRow> = sqlx::query_as(
            "SELECT o.collection_id, o.component, o.data, o.search_text, o.class, o.modified_at,
                    c.owner_id, c.display_name AS collection_name
             FROM dav_objects o JOIN dav_collections c ON c.id = o.collection_id WHERE o.id = $1",
        )
        .bind(id)
        .fetch_optional(&self.db)
        .await?;
        let wanted = if kind == Kind::Event {
            "VEVENT"
        } else {
            "VCARD"
        };
        let Some(row) = row.filter(|row| row.component == wanted) else {
            return self.drop_doc(kind, id).await;
        };
        let (title, mut body) = if kind == Kind::Event {
            event_text(&row.data)
        } else {
            contact_text(&row)
        };
        body.truncate(body.floor_char_boundary(MAX_BODY));
        let locators = if kind == Kind::Event && row.class != "PUBLIC" {
            vec![locate(Place::PrivateOf, row.owner_id)]
        } else {
            vec![locate(Place::Collection, row.collection_id)]
        };
        let doc_id = self
            .store_doc(&NewDoc {
                kind,
                ref_id: id,
                title,
                path: row.collection_name.clone(),
                author_id: Some(row.owner_id),
                modified_at: row.modified_at,
                locators: locators.clone(),
            })
            .await?;
        self.store_chunks(doc_id, kind, &locators, &[body]).await
    }
}
