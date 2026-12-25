use acloud_base::Error;
use acloud_core::Cloud;
use axum::body::Body;
use axum::http::{HeaderValue, header};
use axum::response::Response;
use laravel::prelude::*;
use tokio_util::io::ReaderStream;

use crate::http::Result;
use crate::support::{Account, archive};

#[laravel::query]
pub struct Selection {
    ids: String,
}

fn parse(text: &str) -> std::result::Result<Vec<i64>, Error> {
    let ids: Vec<i64> = text
        .split(',')
        .filter(|part| !part.is_empty())
        .map(str::parse)
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| Error::invalid("ids", "ids are numbers separated by commas"))?;
    if ids.is_empty() || ids.len() > archive::MAX_ENTRIES {
        return Err(Error::invalid("ids", "choose between 1 and 5000 entries"));
    }

    Ok(ids)
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    Query(selection): Query<Selection>,
    cloud: Inject<Cloud>,
) -> Result<Response> {
    let ids = parse(&selection.ids)?;
    let members = archive::plan(&cloud, account.user.id, &ids).await?;
    let blobs = cloud.files.blobs().clone();
    let runtime = tokio::runtime::Handle::current();
    let file = tokio::task::spawn_blocking(move || {
        let temp =
            tempfile::tempfile().map_err(|error| Error::invalid("ids", error.to_string()))?;
        let mut handle = temp
            .try_clone()
            .map_err(|error| Error::invalid("ids", error.to_string()))?;
        archive::write(&mut handle, &members, |hash| {
            std::fs::File::open(runtime.block_on(blobs.local(hash))?)
                .map_err(|error| Error::invalid("ids", error.to_string()))
        })?;
        Ok::<_, Error>(temp)
    })
    .await
    .map_err(|error| Error::invalid("ids", error.to_string()))??;
    let mut file = tokio::fs::File::from_std(file);
    tokio::io::AsyncSeekExt::rewind(&mut file)
        .await
        .map_err(|error| Error::invalid("ids", error.to_string()))?;
    let mut response = Response::new(Body::from_stream(ReaderStream::new(file)));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/zip"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"files.zip\""),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );

    Ok(response)
}
