use acloud_base::Error;
use acloud_base::client_body;
use acloud_files::uploads::{Space, Upload};
use acloud_files::{Put, To};
use axum::body::Body;
use axum::http::StatusCode;
use axum::response::Response;

use crate::dav::conditions::{check_write, write_guard};
use crate::dav::error::DavError;
use crate::dav::headers::plain;
use crate::dav::locks::{Subject, check_if};
use crate::dav::meta::{body_length, lenient_mtime, total_length};
use crate::dav::ops::destination_route;
use crate::dav::propfind::{Depth, Plan};
use crate::dav::put::{check_declared_size, may_write, placed, room_in, written_response};
use crate::dav::render::Ctx;
use crate::dav::resolve::{entry_at, find, parent_dir, split_name};
use crate::dav::rows::ChunkRow;
use crate::dav::state::Call;
use crate::dav::xml::request::refuse;

const FINAL_NAME: &str = ".file";
const MAX_ID_LENGTH: usize = 128;
const MAX_CHUNK_NUMBER: u32 = 10_000;
const MAX_UNPLACED_BYTES: i64 = 100 * 1024 * 1024;
const INTERMEDIATE: &str = "Intermediate uploads must be finalized using MOVE";

fn valid_id(id: &str) -> Result<&str, DavError> {
    let is_valid = (1..=MAX_ID_LENGTH).contains(&id.len())
        && !id.starts_with('.')
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
    if is_valid {
        Ok(id)
    } else {
        Err(DavError::bad_request("Invalid upload id"))
    }
}

fn valid_chunk(name: &str) -> Result<&str, DavError> {
    let number = name
        .parse::<u32>()
        .ok()
        .filter(|number| (1..=MAX_CHUNK_NUMBER).contains(number));
    match (number, name.bytes().all(|byte| byte.is_ascii_digit())) {
        (Some(_), true) => Ok(name),
        _ => Err(DavError::bad_request(
            "Invalid chunk name, must be numeric between 1 and 10000",
        )),
    }
}

pub(crate) fn intermediate() -> DavError {
    DavError::method_not_allowed(INTERMEDIATE)
}

fn upload<'a>(call: &Call, name: &'a str) -> Upload<'a> {
    Upload {
        person: call.user_id(),
        name,
    }
}

async fn upload_limit(call: &Call) -> Result<Option<i64>, DavError> {
    let parent = match destination_route(call) {
        Ok(destination) => {
            let keep = destination.segments.len().saturating_sub(1);
            find(call, &destination.segments[..keep]).await?
        }
        Err(_) => None,
    };
    let folder = match parent {
        Some(parent) => parent,
        None => entry_at(call, &[]).await?,
    };
    room_in(call, folder.node.id).await
}

async fn require_place(call: &Call) -> Result<Option<i64>, DavError> {
    let Ok(destination) = destination_route(call) else {
        return Ok(Some(MAX_UNPLACED_BYTES));
    };
    let (parent, name) = split_name(&destination.segments)?;
    let Some(folder) = find(call, parent).await? else {
        return Ok(Some(MAX_UNPLACED_BYTES));
    };
    may_write(call, folder.node.id, name).await?;
    Ok(None)
}

pub(crate) async fn mkcol(call: Call) -> Result<Response, DavError> {
    match call.route.segments.as_slice() {
        [id] => {
            let id = valid_id(id)?;
            let limit = upload_limit(&call).await?;
            check_declared_size(limit, call.headers())?;
            let cap = require_place(&call).await?;
            match call
                .cloud()
                .uploads
                .begin_capped(upload(&call, id), cap)
                .await
            {
                Ok(()) => Ok(plain(StatusCode::CREATED)),
                Err(Error::AlreadyExists(_)) => {
                    Err(DavError::method_not_allowed("The upload already exists"))
                }
                Err(error) => Err(error.into()),
            }
        }
        [] => Err(DavError::method_not_allowed(
            "The resource you tried to create already exists",
        )),
        _ => Err(DavError::forbidden(
            "Permission denied to create a folder inside an upload",
        )),
    }
}

pub(crate) async fn put(call: Call, body: Body) -> Result<Response, DavError> {
    let [id, chunk] = call.route.segments.as_slice() else {
        return Err(DavError::forbidden(
            "Permission denied to create a file here",
        ));
    };
    let checked = valid_id(id).and_then(|id| Ok((id, valid_chunk(chunk)?)));
    let (id, chunk) = match checked {
        Ok(pair) => pair,
        Err(error) => return Err(refuse(body, error).await),
    };
    let limit = match upload_limit(&call).await {
        Ok(limit) => limit,
        Err(error) => return Err(refuse(body, error).await),
    };
    if let Err(error) = check_declared_size(limit, call.headers()) {
        return Err(refuse(body, error).await);
    }
    let _transfer = call.transfer()?;
    let space = Space {
        limit,
        declared: body_length(call.headers()),
    };
    let stream = client_body(body.into_data_stream());
    call.cloud()
        .uploads
        .put_chunk(upload(&call, id), chunk, stream, space)
        .await?;
    Ok(plain(StatusCode::CREATED))
}

pub(crate) async fn delete(call: Call) -> Result<Response, DavError> {
    match call.route.segments.as_slice() {
        [id] => {
            call.cloud()
                .uploads
                .abort(upload(&call, valid_id(id)?))
                .await?;
            Ok(plain(StatusCode::NO_CONTENT))
        }
        [id, name] if name != FINAL_NAME => {
            call.cloud()
                .uploads
                .delete_chunk(upload(&call, valid_id(id)?), valid_chunk(name)?)
                .await?;
            Ok(plain(StatusCode::NO_CONTENT))
        }
        _ => Err(DavError::forbidden(
            "Only a chunk or a whole upload can be deleted",
        )),
    }
}

pub(crate) async fn finish(call: Call) -> Result<Response, DavError> {
    let [id, name] = call.route.segments.as_slice() else {
        return Err(DavError::forbidden(
            "Only the final file of an upload can be moved",
        ));
    };
    if name != FINAL_NAME {
        return Err(intermediate());
    }
    let id = valid_id(id)?;
    let destination = destination_route(&call)?;
    let (parent_segments, file_name) = split_name(&destination.segments)?;
    let parent = parent_dir(&call, parent_segments).await?;
    let mtime = lenient_mtime(call.headers())?;
    let is_overwrite = call
        .header("overwrite")
        .is_none_or(|value| !value.trim().eq_ignore_ascii_case("f"));
    let existing = find(&call, &destination.segments).await?;
    check_write(call.headers(), existing.as_ref())?;
    let etag = existing.as_ref().map(|entry| entry.node.etag.as_str());
    check_if(&call, &[Subject::new(&destination.segments, etag)]).await?;
    if !is_overwrite && existing.is_some() {
        return Err(DavError::precondition_failed(
            "The destination already exists",
        ));
    }
    let limit = room_in(&call, parent.node.id).await?;
    let blob = call
        .cloud()
        .uploads
        .assemble(upload(&call, id), total_length(call.headers()), limit)
        .await?;
    let guard = write_guard(call.headers(), is_overwrite);
    let put = Put {
        to: To::Folder {
            id: parent.node.id,
            name: file_name,
            clash: guard.clash(),
        },
        blob: &blob,
        mtime,
        checksum: None,
        condition: guard.condition(),
        draft: None,
    };
    let written = placed(&call, &put).await?;
    if let Err(error) = call.cloud().uploads.abort(upload(&call, id)).await
        && !matches!(error, Error::NotFound)
    {
        tracing::warn!(%error, "could not remove an assembled upload");
    }
    let instance = call.dav.instance().await?;
    Ok(written_response(&written, instance, mtime.is_some()))
}

pub(crate) async fn propfind(call: &Call, depth: Depth, plan: &Plan) -> Result<Response, DavError> {
    let instance = call.dav.instance().await?;
    let ctx = Ctx::new(instance, None);
    match call.route.segments.as_slice() {
        [] if depth == Depth::One => Err(DavError::method_not_allowed(
            "Listing members of this collection is disabled",
        )),
        [] => {
            let user = call.route.user.as_deref().unwrap_or_default();
            let prefix = call.route.parent_prefix();
            let mut multistatus = plan.multistatus(ctx, 1);
            multistatus.push(&ChunkRow {
                prefix: &prefix,
                name: user,
                size: None,
            });
            multistatus.finish()
        }
        [id] => folder(call, depth, plan, ctx, valid_id(id)?).await,
        [id, name] => single_chunk(call, plan, ctx, valid_id(id)?, name).await,
        _ => Err(DavError::not_found()),
    }
}

async fn folder(
    call: &Call,
    depth: Depth,
    plan: &Plan,
    ctx: Ctx<'_>,
    id: &str,
) -> Result<Response, DavError> {
    let chunks = call.cloud().uploads.chunks(upload(call, id)).await?;
    let mut multistatus = plan.multistatus(ctx, chunks.len() + 2);
    let prefix = call.route.parent_prefix();
    multistatus.push(&ChunkRow {
        prefix: &prefix,
        name: id,
        size: None,
    });
    if depth == Depth::One {
        let own = call.route.href();
        let total = chunks.iter().map(|chunk| chunk.size).sum();
        multistatus.push(&ChunkRow {
            prefix: &own,
            name: FINAL_NAME,
            size: Some(total),
        });
        for chunk in &chunks {
            multistatus.push(&ChunkRow {
                prefix: &own,
                name: &chunk.name,
                size: Some(chunk.size),
            });
        }
    }
    multistatus.finish()
}

async fn single_chunk(
    call: &Call,
    plan: &Plan,
    ctx: Ctx<'_>,
    id: &str,
    name: &str,
) -> Result<Response, DavError> {
    let chunks = call.cloud().uploads.chunks(upload(call, id)).await?;
    let size = chunks
        .iter()
        .find(|chunk| chunk.name == name)
        .map(|chunk| chunk.size)
        .ok_or_else(DavError::not_found)?;
    let prefix = call.route.parent_prefix();
    let mut multistatus = plan.multistatus(ctx, 1);
    multistatus.push(&ChunkRow {
        prefix: &prefix,
        name,
        size: Some(size),
    });
    multistatus.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_ids_are_restricted_to_safe_characters() {
        assert!(valid_id("web-file-upload-ab12_3.4").is_ok());
        for bad in ["", ".hidden", "a b", "a/b", &"x".repeat(129), "é"] {
            assert!(valid_id(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn chunk_names_are_numbers_from_1_to_10000() {
        assert!(valid_chunk("00001").is_ok());
        assert!(valid_chunk("10000").is_ok());
        for bad in ["0", "10001", "-1", "+1", "1.5", "abc", ".file", ""] {
            assert!(valid_chunk(bad).is_err(), "{bad:?}");
        }
    }
}
