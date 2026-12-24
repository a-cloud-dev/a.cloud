use std::time::Duration;

use acloud_runtime::{Fault, Val};
use reqwest::Method;
use reqwest::header::{HeaderName, HeaderValue};

use crate::convert::{bytes, field, list, malformed, text};

const MAX_HEADERS: usize = 64;
const MAX_HEADER_VALUE: usize = 8 * 1024;
const MAX_URL: usize = 8 * 1024;
pub(super) const MAX_BODY: usize = 32 * 1024 * 1024;
const DEFAULT_TIMEOUT_MS: u32 = 10_000;
const MAX_TIMEOUT_MS: u32 = 30_000;
const PLATFORM_HEADERS: [&str; 8] = [
    "connection",
    "content-length",
    "expect",
    "host",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

pub(super) enum HeaderText {
    Plain(String),
    Secret(String),
    Bearer(String),
    Signed { name: String, claims: String },
}

pub(super) enum Body {
    Empty,
    Bytes(Vec<u8>),
    Blob(String),
}

pub(super) struct Request {
    pub(super) method: Method,
    pub(super) url: String,
    pub(super) headers: Vec<(HeaderName, HeaderText)>,
    pub(super) body: Body,
    pub(super) timeout: Duration,
}

fn method(value: &Val) -> Result<Method, Fault> {
    let Val::Enum(name) = value else {
        return Err(malformed());
    };
    match name.as_str() {
        "get" => Ok(Method::GET),
        "head" => Ok(Method::HEAD),
        "post" => Ok(Method::POST),
        "put" => Ok(Method::PUT),
        "patch" => Ok(Method::PATCH),
        "delete" => Ok(Method::DELETE),
        _ => Err(malformed()),
    }
}

fn header(value: &Val) -> Result<(HeaderName, HeaderText), Fault> {
    let Val::Tuple(pair) = value else {
        return Err(malformed());
    };
    let [name, content] = pair.as_slice() else {
        return Err(malformed());
    };
    let name = HeaderName::from_bytes(text(name)?.as_bytes()).map_err(|_| malformed())?;
    if PLATFORM_HEADERS.contains(&name.as_str()) || name.as_str().starts_with("proxy-") {
        return Err(malformed());
    }
    let Val::Variant(case, Some(payload)) = content else {
        return Err(malformed());
    };
    if case == "bearer-signed" {
        return Ok((name, signed(payload)?));
    }
    let payload = text(payload)?.to_owned();
    if payload.len() > MAX_HEADER_VALUE {
        return Err(malformed());
    }
    match case.as_str() {
        "plain" => {
            HeaderValue::from_str(&payload).map_err(|_| malformed())?;
            Ok((name, HeaderText::Plain(payload)))
        }
        "secret" => Ok((name, HeaderText::Secret(payload))),
        "bearer" => Ok((name, HeaderText::Bearer(payload))),
        _ => Err(malformed()),
    }
}

fn signed(payload: &Val) -> Result<HeaderText, Fault> {
    let Val::Tuple(pair) = payload else {
        return Err(malformed());
    };
    let [name, claims] = pair.as_slice() else {
        return Err(malformed());
    };
    let (name, claims) = (text(name)?.to_owned(), text(claims)?.to_owned());
    if claims.len() > MAX_HEADER_VALUE {
        return Err(malformed());
    }
    Ok(HeaderText::Signed { name, claims })
}

fn body(value: &Val) -> Result<Body, Fault> {
    match value {
        Val::Variant(case, None) if case == "empty" => Ok(Body::Empty),
        Val::Variant(case, Some(payload)) if case == "bytes" => {
            let items = list(payload)?;
            if items.len() > MAX_BODY {
                return Err(malformed());
            }
            Ok(Body::Bytes(bytes(items)?))
        }
        Val::Variant(case, Some(payload)) if case == "blob" => {
            Ok(Body::Blob(text(payload)?.to_owned()))
        }
        _ => Err(malformed()),
    }
}

impl Request {
    pub(super) fn parse(value: &Val) -> Result<Self, Fault> {
        let headers = list(field(value, "headers")?)?;
        let url = text(field(value, "url")?)?;
        if headers.len() > MAX_HEADERS || url.len() > MAX_URL {
            return Err(malformed());
        }
        let Val::U32(wanted) = field(value, "timeout-ms")? else {
            return Err(malformed());
        };
        let millis = match *wanted {
            0 => DEFAULT_TIMEOUT_MS,
            wanted => wanted.min(MAX_TIMEOUT_MS),
        };
        Ok(Self {
            method: method(field(value, "method")?)?,
            url: url.to_owned(),
            headers: headers.iter().map(header).collect::<Result<_, _>>()?,
            body: body(field(value, "body")?)?,
            timeout: Duration::from_millis(u64::from(millis)),
        })
    }
}
