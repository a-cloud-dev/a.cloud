use acloud_base::Error as CoreError;
use laravel::errors::Errors;
use laravel::http::{Request, Response, StatusCode};

use crate::ocs::Ocs;

const BUSY_SECONDS: &str = "5";
const NOT_LOGGED_IN: &str = "Current user is not logged in";

pub fn is_ocs(path: &str) -> bool {
    path.starts_with("/ocs/") || path.starts_with("/index.php/ocs/")
}

pub fn configure(errors: &mut Errors) {
    errors.respond(in_an_envelope);
}

pub fn refused(error: CoreError) -> laravel::Error {
    match error {
        CoreError::NotFound => laravel::abort(404),
        CoreError::Forbidden => laravel::abort(403),
        CoreError::Throttled => laravel::abort_with(429, "too many attempts, retry later"),
        CoreError::Busy => laravel::abort_with(503, "the server is busy, retry shortly")
            .with_header("retry-after", BUSY_SECONDS),
        other => other.into(),
    }
}

fn in_an_envelope(response: Response, error: &laravel::Error, request: &Request) -> Response {
    if !is_ocs(request.path()) {
        return response;
    }
    let ocs = Ocs::from_request(
        request.path(),
        request.uri().query(),
        request.header("accept"),
    );
    let status = response.status();
    if status.is_redirection() || status == StatusCode::UNAUTHORIZED {
        return ocs.failure(StatusCode::UNAUTHORIZED.as_u16(), NOT_LOGGED_IN);
    }
    let message = if status.is_client_error() {
        error.to_string()
    } else {
        "Server Error".to_owned()
    };
    ocs.failure(status.as_u16(), &message)
}
