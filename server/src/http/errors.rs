use acloud_base::Error as CoreError;
use acloud_nextcloud::is_ocs;
use laravel::errors::Errors;
use laravel::http::header;
use laravel::http::{IntoResponse, Json, Redirect, Request, Response, StatusCode};
use laravel::inertia::{self, props};
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::http::failure::{BUSY_SECONDS, Crowded, Failure};

pub fn configure(errors: &mut Errors, _config: &laravel::config::Config) {
    errors.render(|error: &CoreError, _, _| is_busy(error).then(|| Failure::from(CoreError::Busy)));
    errors.render(busy_page);
    errors.render(back_without_what_was_typed);
    errors.respond(|response, error, request| {
        let mut answer = reshape(response, error, request);
        answer.extensions_mut().insert(Refused);
        answer
    });
    errors.respond(ask_to_try_again);
}

fn busy_page(_crowded: &Crowded, request: &Request, status: StatusCode) -> Option<Response> {
    let reason = status.canonical_reason().unwrap_or_default();
    let error = json!({ "status": status.as_u16(), "message": reason, "busy": true });
    let nothing_to_ask_for_later = props! { badges => json!({}), notifications => Value::Null };
    (!request.expects_json()).then(|| {
        inertia::render("Error", nothing_to_ask_for_later.with("error", error))
            .with_status(status)
            .into_response()
    })
}

const fn is_busy(error: &CoreError) -> bool {
    matches!(error, CoreError::Busy)
}

fn ask_to_try_again(response: Response, error: &laravel::Error, request: &Request) -> Response {
    let changes_nothing = request.method().is_safe();
    if error.downcast_ref().is_some_and(is_busy) || (changes_nothing && error.is::<Crowded>()) {
        response.with_header("retry-after", BUSY_SECONDS)
    } else {
        response
    }
}

#[derive(Clone, Copy)]
pub struct Refused;

#[derive(Clone, Debug)]
pub struct Noted {
    pub key: &'static str,
    pub value: String,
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
    let status = response.status();
    if is_ocs(request.path()) || !request.expects_json() {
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
