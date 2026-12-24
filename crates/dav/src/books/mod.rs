mod collections;
mod filters;
mod objects;
pub(crate) mod propfind;
mod report;
mod resolved;
mod rows;
#[cfg(test)]
mod rows_tests;

use axum::body::Body;
use axum::response::Response;

use crate::error::DavError;
use crate::path::encode_path;
use crate::state::Call;

pub(crate) fn principal_href(username: &str) -> String {
    format!(
        "/remote.php/dav/principals/users/{}/",
        encode_path("", &[username.to_owned()])
    )
}

pub(crate) fn collection_href(call: &Call, uri: &str) -> String {
    let mut href = encode_path(&call.route.base, &[uri.to_owned()]);
    href.push('/');
    href
}

fn unsupported(call: &Call) -> DavError {
    DavError::method_not_allowed(format!(
        "The {} method is not allowed here",
        call.parts.method
    ))
}

pub(crate) async fn methods(call: Call, body: Body) -> Result<Response, DavError> {
    match call.parts.method.as_str() {
        "PROPFIND" => crate::propfind::handle(call, body).await,
        "PROPPATCH" => collections::proppatch(call, body).await,
        "MKCOL" => collections::make(call, body).await,
        "DELETE" => objects::delete(call).await,
        "GET" => objects::get(call, false).await,
        "HEAD" => objects::get(call, true).await,
        "PUT" => objects::put(call, body).await,
        "REPORT" => report::handle(call, body).await,
        "COPY" => objects::transfer(call, false).await,
        "MOVE" => objects::transfer(call, true).await,
        _ => Err(unsupported(&call)),
    }
}
