use acloud_core::Error as CoreError;
use laravel::errors::Errors;
use laravel::http::header;
use laravel::http::{Json, Redirect, Request, Response, StatusCode};
use laravel::validation::InvalidInput;
use serde_json::Value;

use crate::http::failure::{BUSY_SECONDS, Failure};
use crate::support::ocs::Ocs;

const RELOAD_HEADER: &str = "x-page-reload";

fn is_ocs(path: &str) -> bool {
    path.starts_with("/ocs/") || path.starts_with("/index.php/ocs/")
}

pub fn configure(errors: &mut Errors, _config: &laravel::config::Config) {
    errors.render(|error: &CoreError, _, _| is_busy(error).then(|| Failure::from(CoreError::Busy)));
    errors.render(back_without_what_was_typed);
    errors.respond(keep_the_page_of_a_guest);
    errors.respond(reshape);
    errors.respond(ask_to_try_again);
}

const fn is_busy(error: &CoreError) -> bool {
    matches!(error, CoreError::Busy)
}

fn ask_to_try_again(response: Response, error: &laravel::Error, _request: &Request) -> Response {
    if error.downcast_ref().is_some_and(is_busy) {
        response.with_header("retry-after", BUSY_SECONDS)
    } else {
        response
    }
}

fn keep_the_page_of_a_guest(
    response: Response,
    error: &laravel::Error,
    request: &Request,
) -> Response {
    let leads_to_sign_in =
        error.status() == StatusCode::UNAUTHORIZED && response.status().is_redirection();
    if leads_to_sign_in && request.header(RELOAD_HEADER).is_some() {
        Response::new(StatusCode::UNAUTHORIZED)
    } else {
        response
    }
}

fn back_without_what_was_typed(
    invalid: &InvalidInput,
    request: &Request,
    status: StatusCode,
) -> Option<Redirect> {
    let is_refused_form = status == StatusCode::UNPROCESSABLE_ENTITY
        && !request.expects_json()
        && request.session().is_ok();
    is_refused_form.then(|| Redirect::back().with_errors(invalid))
}

fn reshape(response: Response, error: &laravel::Error, request: &Request) -> Response {
    let mut status = response.status();
    if is_ocs(request.path()) {
        if status.is_redirection() {
            status = StatusCode::UNAUTHORIZED;
        }
        let ocs = Ocs::from_request(
            request.path(),
            request.uri().query(),
            request.header("accept"),
        );
        let message = if status.as_u16() == 401 {
            "Current user is not logged in".to_owned()
        } else {
            public_message(status, error)
        };

        return ocs.failure(status.as_u16(), &message);
    }
    if !request.expects_json() {
        return response;
    }
    let (field, message) = match error.downcast_ref::<InvalidInput>() {
        Some(invalid) => first_problem(invalid),
        None => (None, public_message(status, error)),
    };
    let is_named_conflict = status.as_u16() == 409 && is_stable_code(&message);
    let code = if (field.is_some() || is_named_conflict) && is_stable_code(&message) {
        message.split(':').next().unwrap_or_default().to_owned()
    } else {
        code_for(
            status.as_u16(),
            response.headers().contains_key("x-csrf-error"),
        )
        .to_owned()
    };
    let body = acloud_api::ApiError {
        code,
        message,
        field,
    };

    let mut rebuilt = Response::new((status, Json(body)));
    for (name, value) in response.headers() {
        if name != header::CONTENT_TYPE && name != header::CONTENT_LENGTH && name != header::ETAG {
            rebuilt.headers_mut().append(name.clone(), value.clone());
        }
    }
    rebuilt
}

fn public_message(status: StatusCode, error: &laravel::Error) -> String {
    if status.is_client_error() {
        error.to_string()
    } else {
        "Server Error".to_owned()
    }
}

fn first_problem(invalid: &InvalidInput) -> (Option<String>, String) {
    let found = serde_json::to_value(invalid)
        .ok()
        .and_then(|value| match value {
            Value::Object(fields) => fields.into_iter().next(),
            _ => None,
        });
    match found {
        Some((field, Value::Array(messages))) => {
            let message = messages
                .first()
                .and_then(Value::as_str)
                .unwrap_or("The input is invalid.")
                .to_owned();
            (Some(field), message)
        }
        _ => (None, "The input is invalid.".to_owned()),
    }
}

const fn code_for(status: u16, is_token_mismatch: bool) -> &'static str {
    match status {
        401 => "unauthorized",
        403 if is_token_mismatch => "csrf",
        403 => "forbidden",
        404 => "not_found",
        405 => "method_not_allowed",
        409 => "conflict",
        412 => "changed",
        423 => "locked",
        413 => "too_large",
        422 => "invalid",
        429 => "throttled",
        507 => "quota_exceeded",
        500..=599 => "internal",
        _ => "error",
    }
}

fn is_stable_code(message: &str) -> bool {
    let name = message.split(':').next().unwrap_or_default();
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
}
