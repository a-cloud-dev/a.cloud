use acloud_base::Error;
use acloud_core::files::{Entry, Target, Written};
use axum::body::Body;
use axum::http::StatusCode;
use axum::http::header::{CONTENT_LENGTH, HOST, TRANSFER_ENCODING};
use axum::response::Response;

use crate::conditions::{check_write, needs_lookup};
use crate::error::DavError;
use crate::headers::{plain, with_entry};
use crate::locks::{Subject, check_if, check_if_entry};
use crate::path::{Area, Route, parse_destination};
use crate::put::written_response;
use crate::resolve::{entry_at, find, parent_dir, split_name};
use crate::state::Call;
use crate::xml::request::refuse;

pub(crate) fn destination_route(call: &Call) -> Result<Route, DavError> {
    let raw = call
        .header("destination")
        .ok_or_else(|| DavError::bad_request("The Destination header is required"))?;
    let route = parse_destination(raw, call.header(HOST.as_str()))?;
    if route.area != Area::Files || !route.is_owned_by(&call.user) {
        return Err(DavError::forbidden("The destination is not in your files"));
    }
    Ok(route)
}

pub(crate) async fn mkcol(call: Call, body: Body) -> Result<Response, DavError> {
    let has_body = call
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|length| length.trim() != "0")
        || call.headers().contains_key(TRANSFER_ENCODING);
    if has_body {
        let error = DavError::unsupported_media("The request body is not supported for MKCOL");
        return Err(refuse(body, error).await);
    }
    let (parent_segments, name) = split_name(&call.route.segments).map_err(|_| {
        DavError::method_not_allowed("The resource you tried to create already exists")
    })?;
    let parent = parent_dir(&call, parent_segments).await?;
    check_if(&call, &[Subject::new(&call.route.segments, None)]).await?;
    let created = match call
        .files()
        .create_dir(call.user_id(), parent.node.id, name)
        .await
    {
        Ok(entry) => entry,
        Err(Error::AlreadyExists(_)) => {
            return Err(DavError::method_not_allowed(
                "The resource you tried to create already exists",
            ));
        }
        Err(error) => return Err(error.into()),
    };
    let instance = call.dav.instance().await?;
    Ok(with_entry(StatusCode::CREATED, &created, instance))
}

pub(crate) async fn delete(call: Call) -> Result<Response, DavError> {
    split_name(&call.route.segments)?;
    let entry = entry_at(&call, &call.route.segments).await?;
    if needs_lookup(call.headers()) {
        check_write(call.headers(), Some(&entry))?;
    }
    check_if_entry(&call, &entry.node.etag).await?;
    call.files().trash(call.user_id(), entry.node.id).await?;
    Ok(plain(StatusCode::NO_CONTENT))
}

fn check_no_cycle(source: &[String], target: &[String]) -> Result<(), DavError> {
    if source == target {
        return Err(DavError::forbidden("Source and destination are the same"));
    }
    if source.starts_with(target) || target.starts_with(source) {
        return Err(DavError::forbidden(
            "A folder cannot be moved or copied onto its own parent or into itself",
        ));
    }
    Ok(())
}

enum Depth {
    Shallow,
    Deep,
}

fn copy_depth(call: &Call) -> Result<Depth, DavError> {
    match call.header("depth").map(str::trim) {
        None | Some("infinity") | Some("Infinity") => Ok(Depth::Deep),
        Some("0") => Ok(Depth::Shallow),
        Some(_) => Err(DavError::bad_request(
            "COPY only supports Depth 0 and infinity",
        )),
    }
}

async fn copy_shallow(
    call: &Call,
    parent_id: i64,
    name: &str,
    existing: Option<&Entry>,
) -> Result<Written, DavError> {
    let files = call.files();
    if let Some(existing) = existing {
        files.trash(call.user_id(), existing.node.id).await?;
    }
    let entry = files.create_dir(call.user_id(), parent_id, name).await?;
    Ok(Written {
        entry,
        is_created: existing.is_none(),
    })
}

pub(crate) async fn move_or_copy(call: Call, is_move: bool) -> Result<Response, DavError> {
    split_name(&call.route.segments)?;
    let destination = destination_route(&call)?;
    let (parent_segments, name) = split_name(&destination.segments)?;
    check_no_cycle(&call.route.segments, &destination.segments)?;
    let depth = if is_move {
        Depth::Deep
    } else {
        copy_depth(&call)?
    };
    let source = entry_at(&call, &call.route.segments).await?;
    let parent = parent_dir(&call, parent_segments).await?;
    let existing = find(&call, &destination.segments).await?;
    let is_overwrite = call
        .header("overwrite")
        .is_none_or(|value| !value.trim().eq_ignore_ascii_case("f"));
    if !is_overwrite && existing.is_some() {
        return Err(DavError::precondition_failed(
            "The destination already exists",
        ));
    }
    let subjects = [
        Subject::new(&call.route.segments, Some(&source.node.etag)),
        Subject::new(
            &destination.segments,
            existing.as_ref().map(|entry| entry.node.etag.as_str()),
        ),
    ];
    check_if(&call, &subjects).await?;
    let target = Target {
        parent_id: parent.node.id,
        name: name.to_owned(),
        is_overwrite,
    };
    let files = call.files();
    let written = match (is_move, depth, source.node.is_dir) {
        (true, _, _) => {
            files
                .relocate(call.user_id(), source.node.id, target)
                .await?
        }
        (false, Depth::Shallow, true) => {
            copy_shallow(&call, parent.node.id, name, existing.as_ref()).await?
        }
        (false, _, _) => files.copy(call.user_id(), source.node.id, target).await?,
    };
    let instance = call.dav.instance().await?;
    Ok(written_response(&written, instance, false))
}
