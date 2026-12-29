use crate::acloud::platform::{http_client, secrets, servers};
use crate::failed;

pub(crate) fn secrets_step(step: &[&str]) -> Option<Result<String, String>> {
    let done = |()| String::new();
    Some(match step {
        ["secret-set", name, value, host] => secrets::set(name, value, host)
            .map(done)
            .map_err(errors!(secrets)),
        ["secret-set-mine", name, value, host] => secrets::set_mine(name, value, host)
            .map(done)
            .map_err(errors!(secrets)),
        ["secret-is-set", name] => secrets::is_set(name)
            .map(|found| found.to_string())
            .map_err(errors!(secrets)),
        ["secret-remove", name] => secrets::remove(name).map(done).map_err(errors!(secrets)),
        ["sign-jwt", name, claims] => secrets::sign_jwt(name, claims).map_err(errors!(secrets)),
        ["sign", name, content] => secrets::sign(name, content.as_bytes())
            .map(|signature| hex(&signature))
            .map_err(errors!(secrets)),
        ["public-key", name] => secrets::public_key(name).map_err(errors!(secrets)),
        ["servers", name] => servers::list(name)
            .map(|found| {
                found
                    .iter()
                    .map(|server| format!("{}:{}", server.host, server.port))
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .map_err(errors!(servers)),
        _ => return None,
    })
}

fn header(written: &str) -> Option<(String, http_client::HeaderValue)> {
    let (name, value) = written.split_once('=')?;
    let (kind, text) = value.split_once(':')?;
    let text = text.to_owned();
    let value = match kind {
        "secret" => http_client::HeaderValue::Secret(text),
        "bearer" => http_client::HeaderValue::Bearer(text),
        "signed" => {
            let (name, claims) = text.split_once('|')?;
            http_client::HeaderValue::BearerSigned((name.to_owned(), claims.to_owned()))
        }
        _ => http_client::HeaderValue::Plain(text),
    };
    Some((name.to_owned(), value))
}

fn request(method: &str, url: &str, body: &str, timeout: &str) -> http_client::Request {
    http_client::Request {
        method: match method {
            "post" => http_client::Method::Post,
            "put" => http_client::Method::Put,
            _ => http_client::Method::Get,
        },
        url: url.to_owned(),
        headers: Vec::new(),
        body: match body.split_once(':') {
            Some(("t", text)) => http_client::Body::Bytes(text.as_bytes().to_vec()),
            Some(("b", "last")) => http_client::Body::Blob(crate::services::last()),
            Some(("b", blob)) => http_client::Body::Blob(blob.to_owned()),
            _ => http_client::Body::Empty,
        },
        timeout_ms: timeout.parse().unwrap_or_default(),
    }
}

fn shown(response: http_client::Response) -> String {
    let content = match response.body {
        http_client::Content::Bytes(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        http_client::Content::Blob(blob) => format!("blob:{}:{}:{}", blob.id, blob.name, blob.size),
    };
    format!("{}|{content}", response.status)
}

pub(crate) fn http_step(step: &[&str]) -> Option<Result<String, String>> {
    let ["http", method, url, body, timeout, headers @ ..] = step else {
        return None;
    };
    let mut wanted = request(method, url, body, timeout);
    wanted.headers = headers
        .iter()
        .filter_map(|written| header(written))
        .collect();
    Some(
        http_client::send(&wanted)
            .map(shown)
            .map_err(errors!(http_client)),
    )
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
