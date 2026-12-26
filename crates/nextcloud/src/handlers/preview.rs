use acloud_base::{Ctx, Error, only};
use acloud_core::Cloud;
use acloud_files::{Entry, Which, find};
use axum::http::HeaderMap;
use laravel::prelude::*;

use crate::errors::refused;
use crate::guard::Client;
use crate::previews::{Previews, Wanted};

const SMALL: u32 = 256;
const LARGE: u32 = 1024;

#[laravel::query]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    file_id: Option<i64>,
    file: Option<String>,
    x: Option<u32>,
    y: Option<u32>,
}

pub async fn show(
    Authenticated(client): Authenticated<Client>,
    Query(preview): Query<Preview>,
    cloud: Inject<Cloud>,
    previews: Inject<dyn Previews>,
    headers: HeaderMap,
) -> laravel::Result<axum::response::Response> {
    let person = client.user.id;
    let entry = wanted_entry(&cloud, person, &preview)
        .await
        .map_err(refused)?;
    let asked = preview.x.unwrap_or(SMALL).max(preview.y.unwrap_or(SMALL));
    let wanted = Wanted {
        person,
        node: &entry.node,
        size: if asked > SMALL { LARGE } else { SMALL },
        headers: &headers,
    };

    previews.paint(wanted).await
}

async fn wanted_entry(cloud: &Cloud, person: i64, preview: &Preview) -> acloud_base::Result<Entry> {
    let mut c = cloud.base.connection().await?;
    let ctx = Ctx::person(person, &cloud.iam);
    let found = match (preview.file_id, preview.file.as_deref()) {
        (Some(id), _) => find(&mut c, &ctx, Which::Ids(&[id])).await?,
        (None, Some(path)) => {
            let segments: Vec<String> = path
                .split('/')
                .filter(|part| !part.is_empty())
                .map(str::to_owned)
                .collect();
            find(&mut c, &ctx, Which::Path(&segments)).await?
        }
        (None, None) => return Err(Error::NotFound),
    };
    only(found)
}
