mod reach;

use super::raw;
use crate::error::{Error, Result};
use serde_json::Value;
use std::collections::BTreeMap;
use ureq::http::Request;

const BODY_LIMIT: u64 = 512 * 1024 * 1024;
const BROWSER_ACCEPT: &str = "text/html, application/xhtml+xml";

pub struct Reply {
    pub status: u16,
    headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn json(&self) -> Result<Value> {
        serde_json::from_slice(&self.body).map_err(|e| {
            Error::new(format!(
                "status {} with a body that is not JSON ({e}): {}",
                self.status,
                self.text_head()
            ))
        })
    }

    pub fn text_head(&self) -> String {
        String::from_utf8_lossy(&self.body)
            .chars()
            .take(200)
            .collect()
    }

    pub fn is_success_or_redirect(&self) -> bool {
        (200..400).contains(&self.status)
    }
}

#[derive(Clone)]
pub struct Client {
    agent: ureq::Agent,
    base: String,
    always: Vec<(String, String)>,
    cookies: BTreeMap<String, String>,
    version: String,
    basic: Option<(String, String)>,
}

impl Client {
    pub fn new(base: &str) -> Self {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .build();
        Self {
            agent: ureq::Agent::new_with_config(config),
            base: base.trim_end_matches('/').to_owned(),
            always: Vec::new(),
            cookies: BTreeMap::new(),
            version: String::new(),
            basic: None,
        }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub fn use_basic_auth(&mut self, user: &str, secret: &str) {
        self.basic = Some((user.to_owned(), secret.to_owned()));
    }

    pub fn send(
        &mut self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
    ) -> Result<Reply> {
        let url = if path.starts_with("http") {
            path.to_owned()
        } else {
            format!("{}{path}", self.base)
        };
        if !raw::is_standard(method) {
            return self.send_raw(method, &url, headers, &body);
        }
        let mut builder = Request::builder().method(method).uri(&url);
        if !self.cookies.is_empty() {
            builder = builder.header("Cookie", cookie_header(&self.cookies));
        }
        if let Some((user, secret)) = &self.basic {
            builder = builder.header(
                "Authorization",
                format!("Basic {}", base64(&format!("{user}:{secret}"))),
            );
        }
        for (name, value) in &self.always {
            builder = builder.header(name, value);
        }
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        let request = builder
            .body(body)
            .map_err(|e| Error::new(format!("{method} {url}: {e}")))?;
        let mut response = self
            .agent
            .run(request)
            .map_err(|e| Error::new(format!("{method} {url}: {e}")))?;
        let headers: Vec<(String, String)> = response
            .headers()
            .iter()
            .map(|(n, v)| (n.to_string(), v.to_str().unwrap_or("").to_owned()))
            .collect();
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .with_config()
            .limit(BODY_LIMIT)
            .read_to_vec()
            .map_err(|e| Error::new(format!("{method} {url}: reading the body: {e}")))?;
        for (name, value) in &headers {
            if name.eq_ignore_ascii_case("set-cookie") {
                remember(&mut self.cookies, value);
            }
        }
        Ok(Reply {
            status,
            headers,
            body,
        })
    }

    fn send_raw(
        &mut self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<Reply> {
        let mut sent: Vec<(String, String)> = headers
            .iter()
            .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
            .chain(self.always.iter().cloned())
            .collect();
        if !self.cookies.is_empty() {
            sent.push(("Cookie".to_owned(), cookie_header(&self.cookies)));
        }
        if let Some((user, secret)) = &self.basic {
            sent.push((
                "Authorization".to_owned(),
                format!("Basic {}", base64(&format!("{user}:{secret}"))),
            ));
        }
        let raw = raw::exchange(method, url, &sent, body)?;

        Ok(Reply {
            status: raw.status,
            headers: raw.headers,
            body: raw.body,
        })
    }

    pub fn load_html(&mut self, path: &str) -> Result<Reply> {
        let reply = self.send("GET", path, &[("Accept", BROWSER_ACCEPT)], Vec::new())?;
        if let Some(version) = page_version(&reply.text_head_full()) {
            self.version = version;
        }
        Ok(reply)
    }

    pub fn page(&mut self, path: &str) -> Result<Reply> {
        let version = self.version.clone();
        self.send("GET", path, &inertia_headers(&version), Vec::new())
    }

    pub fn visit(&mut self, method: &str, path: &str, body: &Value) -> Result<Reply> {
        let version = self.version.clone();
        let xsrf = self.xsrf();
        let mut headers = inertia_headers(&version);
        headers.push(("Content-Type", "application/json"));
        headers.push(("X-XSRF-TOKEN", &xsrf));
        self.send(method, path, &headers, body.to_string().into_bytes())
    }

    pub fn fetch(&mut self, method: &str, path: &str, body: Option<&Value>) -> Result<Reply> {
        let xsrf = self.xsrf();
        let mut headers = vec![
            ("Accept", "application/json"),
            ("X-Requested-With", "XMLHttpRequest"),
            ("X-XSRF-TOKEN", xsrf.as_str()),
        ];
        if body.is_some() {
            headers.push(("Content-Type", "application/json"));
        }
        let payload = body.map(|b| b.to_string().into_bytes()).unwrap_or_default();
        self.send(method, path, &headers, payload)
    }

    pub fn upload(&mut self, path: &str, bytes: Vec<u8>) -> Result<Reply> {
        let xsrf = self.xsrf();
        let headers = [
            ("Accept", "application/json"),
            ("Content-Type", "application/octet-stream"),
            ("X-XSRF-TOKEN", xsrf.as_str()),
        ];
        self.send("PUT", path, &headers, bytes)
    }

    fn xsrf(&self) -> String {
        self.cookies
            .get("XSRF-TOKEN")
            .map(|v| percent_decode(v))
            .unwrap_or_default()
    }
}

impl Reply {
    fn text_head_full(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

fn inertia_headers(version: &str) -> Vec<(&str, &str)> {
    vec![
        ("X-Inertia", "true"),
        ("X-Requested-With", "XMLHttpRequest"),
        ("Accept", BROWSER_ACCEPT),
        ("X-Inertia-Version", version),
    ]
}

pub fn page_version(html: &str) -> Option<String> {
    let decoded = html.replace("&quot;", "\"");
    let start = decoded.find("\"version\":\"")? + "\"version\":\"".len();
    let end = decoded[start..].find('"')?;
    Some(decoded[start..start + end].to_owned())
}

fn cookie_header(cookies: &BTreeMap<String, String>) -> String {
    cookies
        .iter()
        .map(|(n, v)| format!("{n}={v}"))
        .collect::<Vec<_>>()
        .join("; ")
}

pub fn remember(cookies: &mut BTreeMap<String, String>, set_cookie: &str) {
    let pair = set_cookie.split(';').next().unwrap_or("");
    let Some((name, value)) = pair.split_once('=') else {
        return;
    };
    let expired = set_cookie.to_lowercase().contains("max-age=0") || value.is_empty();
    if expired {
        cookies.remove(name.trim());
    } else {
        cookies.insert(name.trim().to_owned(), value.trim().to_owned());
    }
}

pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn base64(text: &str) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in text.as_bytes().chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |acc, (i, b)| acc | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(TABLE[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn helpers_decode_cookies_versions_and_base64() {
        assert_eq!(percent_decode("a%3Db%20c"), "a=b c");
        assert_eq!(base64("user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64("ab"), "YWI=");
        assert_eq!(
            page_version("<div data-page='{&quot;version&quot;:&quot;abc123&quot;}'>"),
            Some("abc123".to_owned())
        );
        let mut jar = BTreeMap::new();
        remember(&mut jar, "XSRF-TOKEN=t%3D; Path=/; SameSite=Lax");
        remember(&mut jar, "session=s1; HttpOnly");
        remember(&mut jar, "session=; Max-Age=0");
        assert_eq!(cookie_header(&jar), "XSRF-TOKEN=t%3D");
    }

    #[test]
    fn client_keeps_cookies_and_echoes_the_xsrf_token_like_a_browser() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for turn in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buffer = [0u8; 4096];
                let read = stream.read(&mut buffer).unwrap();
                seen.push(String::from_utf8_lossy(&buffer[..read]).to_lowercase());
                let cookie = if turn == 0 {
                    "Set-Cookie: XSRF-TOKEN=abc%3D; Path=/\r\n"
                } else {
                    ""
                };
                let reply = format!(
                    "HTTP/1.1 200 OK\r\n{cookie}Content-Length: 2\r\nConnection: close\r\n\r\n{{}}"
                );
                stream.write_all(reply.as_bytes()).unwrap();
            }
            seen
        });
        let mut client = Client::new(&format!("http://127.0.0.1:{port}/"));
        client.load_html("/login").unwrap();
        let reply = client
            .fetch("POST", "/x", Some(&serde_json::json!({"a": 1})))
            .unwrap();
        assert_eq!(reply.status, 200);
        let seen = server.join().unwrap();
        assert!(seen[1].contains("cookie: xsrf-token=abc%3d"));
        assert!(seen[1].contains("x-xsrf-token: abc="));
        assert!(seen[1].starts_with("post /x"));
    }
}
