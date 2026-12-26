use acloud_api::FileList;
use acloud_core::Cloud;
use acloud_files::{Of, Search, Within};
use laravel::prelude::*;

use crate::http::Result;
use crate::support::{Account, drive, picking, views};

const LIMIT: u16 = 8;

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
    let search = Search {
        text: query,
        within: Within::Everything,
        is_dir: picking::wanted_kind(&suggest.kind)?,
        types: &picking::accepted_types(&suggest.accept)?,
    };
    let entries = if query.is_empty() && suggest.kind.is_empty() {
        Vec::new()
    } else {
        let of = Of::Matching(&search);
        views::file_entries(&drive::first(&cloud, account.user.id, of, LIMIT).await?)
    };

    Ok(Json(FileList {
        entries,
        next: None,
    }))
}
