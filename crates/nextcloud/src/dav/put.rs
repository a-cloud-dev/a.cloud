use acloud_base::client_body;
use axum::body::Body;
use axum::http::StatusCode;
use axum::response::Response;

use acloud_files::locks::{Spot, require_free};
use acloud_files::uploads::Space;
use acloud_files::{Put, To, Written, no_room, require_writable, room};

use crate::dav::conditions::{check_write, needs_lookup, write_guard};
use crate::dav::error::DavError;
use crate::dav::headers::{OC_MTIME, add_entry_headers, plain, value};
use crate::dav::locks::{Subject, check_if};
use crate::dav::meta::{
    Digest, auto_mkcol, body_length, checksum_header, declared_length, request_mtime, total_length,
};
use crate::dav::resolve::{ensure_dirs, find, parent_dir, split_name};
use crate::dav::state::Call;
use crate::dav::xml::request::refuse;

const EARLY_LOCK_CHECK_BYTES: i64 = 1024 * 1024;

pub(crate) fn written_response(
    written: &Written,
    instance: &str,
    mtime_accepted: bool,
) -> Response {
    let status = if written.is_created {
        StatusCode::CREATED
    } else {
        StatusCode::NO_CONTENT
    };
    let mut response = plain(status);
    add_entry_headers(response.headers_mut(), &written.entry, instance);
    if mtime_accepted {
        response.headers_mut().insert(OC_MTIME, value("accepted"));
    }
    response
}

pub(crate) fn check_declared_size(
    limit: Option<i64>,
    headers: &axum::http::HeaderMap,
) -> Result<(), DavError> {
    match limit {
        Some(limit) if declared_length(headers) > limit => Err(DavError::insufficient_storage()),
        _ => Ok(()),
    }
}

pub(crate) async fn handle(call: Call, body: Body) -> Result<Response, DavError> {
    let (parent_id, mtime) = match prepare(&call).await {
        Ok(prepared) => prepared,
        Err(error) => return Err(refuse(body, error).await),
    };
    let (_, name) = split_name(&call.route.segments)?;
    match store_and_put(&call, body, parent_id, name, mtime).await {
        Err(error) if error.status() == StatusCode::INSUFFICIENT_STORAGE => {
            Err(named_quota(&call, parent_id, error).await)
        }
        other => other,
    }
}

async fn prepare(call: &Call) -> Result<(i64, Option<i64>), DavError> {
    let (parent_segments, _) = split_name(&call.route.segments)?;
    let headers = call.headers();
    let parent = if auto_mkcol(headers) {
        ensure_dirs(call, parent_segments).await?
    } else {
        parent_dir(call, parent_segments).await?
    };
    let is_large = declared_length(headers) > EARLY_LOCK_CHECK_BYTES;
    let existing = match needs_lookup(headers) || is_large {
        true => find(call, &call.route.segments).await?,
        false => None,
    };
    if needs_lookup(headers) {
        check_write(headers, existing.as_ref())?;
    }
    if is_large {
        let spot = existing
            .as_ref()
            .map_or(Spot::NewIn(parent.node.id), |entry| {
                Spot::Node(entry.node.id)
            });
        let mut c = call.cloud().base.connection().await?;
        require_free(&mut c, &call.ctx(), &[spot]).await?;
    }
    let etag = existing.as_ref().map(|entry| entry.node.etag.as_str());
    check_if(call, &[Subject::new(&call.route.segments, etag)]).await?;
    Ok((parent.node.id, request_mtime(headers)?))
}

async fn named_quota(call: &Call, parent_id: i64, error: DavError) -> DavError {
    let named = async {
        let mut c = call.cloud().base.connection().await?;
        no_room(&mut c, &call.ctx(), parent_id).await
    };
    named.await.map_or(error, DavError::from)
}

pub(crate) async fn room_in(call: &Call, folder: i64) -> Result<Option<i64>, DavError> {
    let mut c = call.cloud().base.connection().await?;
    Ok(room(&mut c, &call.ctx(), folder).await?)
}

pub(crate) async fn may_write(call: &Call, folder: i64, name: &str) -> Result<(), DavError> {
    let mut c = call.cloud().base.connection().await?;
    Ok(require_writable(&mut c, &call.ctx(), (folder, name), true).await?)
}

pub(crate) async fn placed(call: &Call, put: &Put<'_>) -> Result<Written, DavError> {
    let mut tx = call.cloud().base.begin();
    let written = acloud_files::put(&mut tx, &call.ctx(), put).await?;
    tx.commit().await?;
    Ok(written)
}

async fn store_and_put(
    call: &Call,
    body: Body,
    parent_id: i64,
    name: &str,
    mtime: Option<i64>,
) -> Result<Response, DavError> {
    let headers = call.headers();
    let limit = room_in(call, parent_id).await?;
    if let Err(error) = check_declared_size(limit, headers) {
        return Err(refuse(body, error).await);
    }
    if let Err(error) = may_write(call, parent_id, name).await {
        return Err(refuse(body, error).await);
    }
    let _transfer = call.transfer()?;
    let (stored, digest) = call
        .cloud()
        .uploads
        .put_whole(
            call.user_id(),
            client_body(body.into_data_stream()),
            Space {
                limit,
                declared: body_length(headers),
            },
            Digest::from_headers(headers),
        )
        .await?;
    if let Some(digest) = digest {
        digest.verify()?;
    }
    if total_length(headers).is_some_and(|expected| expected != stored.size) {
        return Err(DavError::bad_request(format!(
            "Expected filesize of {} bytes but received {} bytes",
            total_length(headers).unwrap_or(0),
            stored.size
        )));
    }
    let guard = write_guard(headers, true);
    let checksum = checksum_header(headers);
    let put = Put {
        to: To::Folder {
            id: parent_id,
            name,
            clash: guard.clash(),
        },
        blob: &stored,
        mtime,
        checksum: checksum.as_deref(),
        condition: guard.condition(),
        draft: None,
    };
    let written = placed(call, &put).await?;
    let instance = call.dav.instance().await?;
    Ok(written_response(&written, instance, mtime.is_some()))
}
