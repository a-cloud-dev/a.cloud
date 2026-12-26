use acloud_rights::zones::FilesClosed;
use acloud_core::plugins::DEFAULT_COMPONENT_SCOPE;
use std::sync::Arc;

use acloud_core::users::User;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderName, HeaderValue, Method, StatusCode, header};
use axum::response::Response;

use crate::dav::error::{ALLOWED_METHODS, DavError};
use crate::dav::ifheader::IfHeader;
use crate::dav::path::{Area, Route};
use crate::dav::state::{Call, Dav};
use crate::dav::{
    auth, chunking, get, locking, ops, propfind, proppatch, put, report, search, trash,
};

const MS_AUTHOR_VIA: HeaderName = HeaderName::from_static("ms-author-via");

pub(crate) async fn handle(State(dav): State<Arc<Dav>>, request: Request) -> Response {
    match serve(dav, request).await {
        Ok(response) => response,
        Err(error) => error.into_response(),
    }
}

const COMPLIANCE: [&str; 3] = ["1", "2", "3"];

async fn compliance(dav: &Dav) -> Result<HeaderValue, DavError> {
    let declared = dav
        .cloud
        .plugins
        .served
        .table(DEFAULT_COMPONENT_SCOPE)
        .await?;
    let added = declared
        .compliance
        .iter()
        .map(String::as_str)
        .filter(|word| !COMPLIANCE.contains(word));
    let words: Vec<&str> = COMPLIANCE.iter().copied().chain(added).collect();
    Ok(HeaderValue::try_from(words.join(", "))
        .unwrap_or_else(|_| HeaderValue::from_static("1, 2, 3")))
}

fn options(words: HeaderValue) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = StatusCode::OK;
    let headers = response.headers_mut();
    headers.insert("dav", words);
    headers.insert(header::ALLOW, HeaderValue::from_static(ALLOWED_METHODS));
    headers.insert(MS_AUTHOR_VIA, HeaderValue::from_static("DAV"));
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from_static("0"));
    response
}

fn authorize(route: &Route, user: &User) -> Result<(), DavError> {
    if route.is_owned_by(user) {
        Ok(())
    } else if route.area == Area::Uploads {
        Err(DavError::forbidden(
            "Cannot use another user's uploads folder",
        ))
    } else {
        Err(DavError::not_found())
    }
}

fn keep_to_the_zone(parts: &Parts, route: &Route) -> Result<(), DavError> {
    let gives_files = matches!(route.area, Area::Files | Area::Uploads | Area::Trash)
        || parts.method.as_str() == "SEARCH";
    if gives_files && parts.extensions.get::<FilesClosed>().is_some() {
        return Err(DavError::forbidden(
            "Files are not available from this network",
        ));
    }
    Ok(())
}

async fn serve(dav: Arc<Dav>, request: Request) -> Result<Response, DavError> {
    let (parts, body) = request.into_parts();
    if parts.method == Method::OPTIONS {
        return Ok(options(compliance(&dav).await?));
    }
    let user = auth::authenticate(&dav.cloud, &parts).await?;
    let route = Route::parse(parts.uri.path())?;
    authorize(&route, &user)?;
    keep_to_the_zone(&parts, &route)?;
    let if_header = parts
        .headers
        .get("if")
        .and_then(|value| value.to_str().ok())
        .map(IfHeader::parse)
        .transpose()?;
    let call = Call {
        dav,
        user,
        route,
        parts,
        tokens: if_header.as_ref().map(IfHeader::tokens).unwrap_or_default(),
        if_header,
    };
    match call.route.area {
        Area::Root | Area::Principals => virtual_methods(call, body).await,
        Area::Files => file_methods(call, body).await,
        Area::Uploads => upload_methods(call, body).await,
        Area::Trash => trash_methods(call, body).await,
    }
}

fn unsupported(call: &Call) -> DavError {
    DavError::method_not_allowed(format!(
        "The {} method is not allowed here",
        call.parts.method
    ))
}

async fn virtual_methods(call: Call, body: Body) -> Result<Response, DavError> {
    match call.parts.method.as_str() {
        "PROPFIND" => propfind::handle(call, body).await,
        "SEARCH" if call.route.area == Area::Root => search::handle(call, body).await,
        _ => Err(unsupported(&call)),
    }
}

async fn file_methods(call: Call, body: Body) -> Result<Response, DavError> {
    match call.parts.method.as_str() {
        "PROPFIND" => propfind::handle(call, body).await,
        "PROPPATCH" => proppatch::handle(call, body).await,
        "GET" => get::handle(call, false).await,
        "HEAD" => get::handle(call, true).await,
        "PUT" => put::handle(call, body).await,
        "MKCOL" => ops::mkcol(call, body).await,
        "DELETE" => ops::delete(call).await,
        "MOVE" => ops::move_or_copy(call, true).await,
        "COPY" => ops::move_or_copy(call, false).await,
        "REPORT" => report::handle(call, body).await,
        "LOCK" => locking::lock(call, body).await,
        "UNLOCK" => locking::unlock(&call).await,
        "SEARCH" => search::handle(call, body).await,
        _ => Err(unsupported(&call)),
    }
}

async fn upload_methods(call: Call, body: Body) -> Result<Response, DavError> {
    match call.parts.method.as_str() {
        "PROPFIND" => propfind::handle(call, body).await,
        "MKCOL" => chunking::mkcol(call).await,
        "PUT" => chunking::put(call, body).await,
        "DELETE" => chunking::delete(call).await,
        "MOVE" => chunking::finish(call).await,
        "GET" | "HEAD" | "COPY" => Err(chunking::intermediate()),
        _ => Err(unsupported(&call)),
    }
}

async fn trash_methods(call: Call, body: Body) -> Result<Response, DavError> {
    match call.parts.method.as_str() {
        "PROPFIND" => propfind::handle(call, body).await,
        "GET" => trash::get(call, false).await,
        "HEAD" => trash::get(call, true).await,
        "MOVE" => trash::restore(call).await,
        "DELETE" => trash::delete(call).await,
        "PUT" | "MKCOL" | "PROPPATCH" | "COPY" => Err(DavError::forbidden(
            "Not allowed to change the trash bin this way",
        )),
        _ => Err(unsupported(&call)),
    }
}
