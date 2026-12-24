use acloud_core::Error;
use acloud_core::collections::{MAX_OBJECT_BYTES, Transfer};
use axum::body::Body;
use axum::http::header::{CONTENT_LENGTH, CONTENT_TYPE, ETAG, LAST_MODIFIED};
use axum::http::{HeaderValue, StatusCode};
use axum::response::Response;

use super::resolved::resolve;
use crate::conditions::{unquote, write_condition};
use crate::date::http_date;
use crate::error::DavError;
use crate::headers::{plain, quoted, value};
use crate::path::parse_destination;
use crate::state::Call;
use crate::xml::request::read_limited;

pub(super) const CONTENT: &str = "text/vcard; charset=utf-8";

fn object_target(call: &Call) -> Result<(&str, &str), DavError> {
    match call.route.segments.as_slice() {
        [collection, object] => Ok((collection, object)),
        _ => Err(DavError::method_not_allowed(
            "Contacts live inside an address book",
        )),
    }
}

pub(crate) async fn get(call: Call, is_head: bool) -> Result<Response, DavError> {
    let (collection, object_uri) = object_target(&call)?;
    let access = resolve(&call, collection).await?;
    let object = call
        .cloud()
        .collections
        .object(access.owner, &access.uri, object_uri)
        .await?;
    let mut response = Response::new(if is_head {
        Body::empty()
    } else {
        Body::from(object.data)
    });
    let headers = response.headers_mut();
    headers.insert(ETAG, value(&quoted(&object.etag)));
    headers.insert(LAST_MODIFIED, value(&http_date(object.modified_at)));
    headers.insert(CONTENT_LENGTH, value(&object.size.to_string()));
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(CONTENT));
    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    Ok(response)
}

fn unique_uid(error: Error, collection: &str) -> DavError {
    match error {
        Error::AlreadyExists(uid) => DavError::conflict(format!(
            "The UID {uid} is already used by another object in {collection} (no-uid-conflict)"
        )),
        other => other.into(),
    }
}

pub(crate) async fn put(call: Call, body: Body) -> Result<Response, DavError> {
    let (collection, object_uri) = match object_target(&call) {
        Ok(target) => target,
        Err(error) => return Err(crate::xml::request::refuse(body, error).await),
    };
    let bytes = read_limited(call.headers(), body, MAX_OBJECT_BYTES).await?;
    let data =
        String::from_utf8(bytes).map_err(|_| DavError::bad_request("The object is not UTF-8"))?;
    let condition = write_condition(call.headers(), true);
    let access = resolve(&call, collection).await?;
    access.require_write()?;
    let stored = call
        .cloud()
        .collections
        .put(access.owner, &access.uri, object_uri, &data, condition)
        .await
        .map_err(|error| unique_uid(error, collection))?;
    let status = if stored.is_created {
        StatusCode::CREATED
    } else {
        StatusCode::NO_CONTENT
    };
    let mut response = plain(status);
    response
        .headers_mut()
        .insert(ETAG, value(&quoted(&stored.object.etag)));
    Ok(response)
}

pub(crate) async fn transfer(call: Call, is_move: bool) -> Result<Response, DavError> {
    let [from, object] = call.route.segments.as_slice() else {
        return Err(DavError::method_not_allowed(
            "Only objects can be copied or moved",
        ));
    };
    let raw = call
        .header("destination")
        .ok_or_else(|| DavError::bad_request("The Destination header is required"))?;
    let destination = parse_destination(raw, call.header("host"))?;
    let same_home = destination.area == call.route.area && destination.is_owned_by(&call.user);
    let [to, new_object] = destination.segments.as_slice() else {
        return Err(DavError::bad_request(
            "The destination must be an object in a collection",
        ));
    };
    if !same_home {
        return Err(DavError::forbidden(
            "Objects can only go to your own address books",
        ));
    }
    if from.contains("_shared_by_") || to.contains("_shared_by_") {
        return Err(DavError::forbidden(
            "Objects cannot be copied or moved to or from shared address books",
        ));
    }
    let is_overwrite = call
        .header("overwrite")
        .is_none_or(|value| !value.trim().eq_ignore_ascii_case("f"));
    let plan = Transfer {
        from,
        object,
        to,
        new_object,
        is_move,
        is_overwrite,
    };
    let stored = call
        .cloud()
        .collections
        .transfer(call.user_id(), plan)
        .await
        .map_err(|error| unique_uid(error, to))?;
    let status = if stored.is_created {
        StatusCode::CREATED
    } else {
        StatusCode::NO_CONTENT
    };
    let mut response = plain(status);
    response
        .headers_mut()
        .insert(ETAG, value(&quoted(&stored.object.etag)));
    Ok(response)
}

pub(crate) async fn delete(call: Call) -> Result<Response, DavError> {
    match call.route.segments.as_slice() {
        [collection] if collection.contains("_shared_by_") => {
            call.cloud()
                .collections
                .leave(call.user_id(), collection)
                .await?;
            Ok(plain(StatusCode::NO_CONTENT))
        }
        [collection] => {
            call.cloud()
                .collections
                .delete(call.user_id(), collection)
                .await?;
            Ok(plain(StatusCode::NO_CONTENT))
        }
        [collection, object] => {
            let access = resolve(&call, collection).await?;
            access.require_write()?;
            let wanted = call
                .header("if-match")
                .map(unquote)
                .filter(|tag| *tag != "*");
            call.cloud()
                .collections
                .remove(access.owner, &access.uri, object, wanted)
                .await?;
            Ok(plain(StatusCode::NO_CONTENT))
        }
        _ => Err(DavError::method_not_allowed("The home cannot be deleted")),
    }
}
