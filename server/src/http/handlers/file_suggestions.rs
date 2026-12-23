use acloud_api::FileList;
use acloud_core::Cloud;
use acloud_core::files::Picking;
use laravel::prelude::*;

use crate::http::Result;
use crate::support::{Account, views};

const LIMIT: i64 = 8;

#[laravel::query]
pub struct Suggest {
    #[default]
    q: String,
    #[default]
    kind: String,
    #[default]
    accept: String,
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    Query(suggest): Query<Suggest>,
    cloud: Inject<Cloud>,
) -> Result<Json<FileList>> {
    let query = suggest.q.trim();
    let picking = Picking::parse(&suggest.kind, &suggest.accept)?;
    let entries = if query.is_empty() && suggest.kind.is_empty() {
        Vec::new()
    } else {
        let found = cloud.files.suggest(account.user.id, query, LIMIT, &picking);
        views::file_entries(&found.await?)
    };

    Ok(Json(FileList {
        entries,
        next: None,
    }))
}
