use std::net::IpAddr;

use acloud_core::capabilities::CapabilityError;
use acloud_runtime::Val;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, COOKIE, HeaderMap, HeaderValue, LOCATION};
use reqwest::{Client, Method, Response, StatusCode, Url};
use url::Host;

use super::outbound::Refused;
use super::request::{Body, HeaderText, MAX_BODY, Request};
use super::{Exchange, Gateway};

const MAX_REDIRECTS: usize = 5;
const CHUNK: u32 = 1024 * 1024;

type Outcome<T> = Result<T, CapabilityError>;

struct Target {
    url: Url,
    host: String,
    port: u16,
}

fn invalid(reason: &str) -> CapabilityError {
    CapabilityError::Invalid(reason.into())
}

impl Gateway {
    fn target(&self, url: Url) -> Outcome<Target> {
        if url.scheme() != "https" {
            return Err(invalid("only https"));
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(invalid("no user name or password in the address"));
        }
        let Some(Host::Domain(host)) = url.host() else {
            return Err(CapabilityError::Denied);
        };
        let host = host.to_owned();
        let Some(port) = url.port_or_known_default() else {
            return Err(CapabilityError::Denied);
        };
        Ok(Target { url, host, port })
    }

    async fn route(
        &self,
        exchange: &Exchange<'_>,
        target: &Target,
    ) -> Outcome<(Client, fn(IpAddr) -> bool)> {
        let server = exchange
            .capabilities
            .server_at(exchange.invocation, &target.host, target.port)
            .await?;
        if let Some(server) = server {
            let client = self.client_of(&server, target.port)?;
            return Ok((client, self.outbound.permitted(server.in_network)));
        }
        if target.port != self.outbound.port {
            return Err(CapabilityError::Denied);
        }
        exchange
            .capabilities
            .require_host(exchange.invocation, &target.host)
            .await?;
        Ok((self.client.clone(), self.outbound.permits))
    }

    async fn headers(
        &self,
        exchange: &Exchange<'_>,
        host: &str,
        wanted: &[(reqwest::header::HeaderName, HeaderText)],
    ) -> Outcome<HeaderMap> {
        let mut headers = HeaderMap::new();
        for (name, content) in wanted {
            let (name_of_secret, prefix) = match content {
                HeaderText::Plain(plain) => {
                    let value = HeaderValue::from_str(plain).map_err(|_| invalid("header"))?;
                    headers.append(name, value);
                    continue;
                }
                HeaderText::Secret(secret) => (secret, ""),
                HeaderText::Bearer(secret) => (secret, "Bearer "),
            };
            let secret = exchange
                .capabilities
                .secret_for_host(exchange.invocation, name_of_secret, host)
                .await?;
            let mut value = HeaderValue::from_str(&format!("{prefix}{}", secret.reveal()))
                .map_err(|_| invalid("this secret cannot be a header"))?;
            value.set_sensitive(true);
            headers.append(name, value);
        }
        Ok(headers)
    }

    async fn payload(&self, exchange: &Exchange<'_>, body: &Body) -> Outcome<Vec<u8>> {
        let id = match body {
            Body::Empty => return Ok(Vec::new()),
            Body::Bytes(bytes) => return Ok(bytes.clone()),
            Body::Blob(id) => id,
        };
        let (capabilities, invocation) = (exchange.capabilities, exchange.invocation);
        let found = capabilities.blob(invocation, id, exchange.blobs).await?;
        if found.size > MAX_BODY as u64 {
            return Err(CapabilityError::Limit("a request is 32 MiB at most".into()));
        }
        let mut content = Vec::new();
        while (content.len() as u64) < found.size {
            let range = (content.len() as u64, CHUNK);
            let part = capabilities
                .read_blob(invocation, id, range, exchange.blobs)
                .await?;
            if part.is_empty() {
                return Err(CapabilityError::Unavailable);
            }
            content.extend(part);
        }
        Ok(content)
    }

    async fn hop(
        &self,
        exchange: &mut Exchange<'_>,
        target: &Target,
        request: &Request,
        body: &[u8],
    ) -> Outcome<Response> {
        self.admit(exchange.invocation, exchange.used)?;
        let (client, permits) = self.route(exchange, target).await?;
        let headers = self
            .headers(exchange, &target.host, &request.headers)
            .await?;
        let mut outgoing = client
            .request(request.method.clone(), target.url.clone())
            .headers(headers);
        if !body.is_empty() {
            outgoing = outgoing.body(body.to_vec());
        }
        let response = outgoing
            .send()
            .await
            .map_err(|error| failed(&target.host, &error))?;
        let is_allowed = response
            .remote_addr()
            .is_some_and(|address| permits(address.ip()));
        if is_allowed {
            Ok(response)
        } else {
            Err(CapabilityError::Denied)
        }
    }

    async fn follow(&self, exchange: &mut Exchange<'_>, mut request: Request) -> Outcome<Val> {
        let first = Url::parse(&request.url).map_err(|_| invalid("not an address"))?;
        let mut target = self.target(first)?;
        let mut body = self.payload(exchange, &request.body).await?;
        for _ in 0..=MAX_REDIRECTS {
            let response = self.hop(exchange, &target, &request, &body).await?;
            let Some(next) = redirected(&response, &target.url)? else {
                return self.answer(exchange, &target.url, response).await;
            };
            let next = self.target(next)?;
            if next.host != target.host {
                request.headers.retain(|(name, content)| {
                    matches!(content, HeaderText::Plain(_))
                        && name != AUTHORIZATION
                        && name != COOKIE
                });
            }
            if rewrites_to_get(response.status(), &request.method) {
                request.method = Method::GET;
                request.headers.retain(|(name, _)| name != CONTENT_TYPE);
                body.clear();
            }
            target = next;
        }
        Err(CapabilityError::Limit("too many redirects".into()))
    }

    pub(super) async fn send(&self, mut exchange: Exchange<'_>, request: Request) -> Outcome<Val> {
        let timeout = request.timeout;
        tokio::time::timeout(timeout, self.follow(&mut exchange, request))
            .await
            .map_err(|_| CapabilityError::Limit("the request took too long".into()))?
    }
}

fn redirected(response: &Response, from: &Url) -> Outcome<Option<Url>> {
    let status = response.status();
    let is_redirect = matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308);
    let Some(location) = response.headers().get(LOCATION).filter(|_| is_redirect) else {
        return Ok(None);
    };
    let location = location.to_str().map_err(|_| invalid("redirect"))?;
    from.join(location)
        .map(Some)
        .map_err(|_| invalid("redirect"))
}

fn rewrites_to_get(status: StatusCode, method: &Method) -> bool {
    status == StatusCode::SEE_OTHER
        || (matches!(status.as_u16(), 301 | 302) && method == Method::POST)
}

pub(super) fn failed(host: &str, error: &reqwest::Error) -> CapabilityError {
    let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(found) = cause {
        if found.is::<Refused>() {
            return CapabilityError::Denied;
        }
        cause = found.source();
    }
    tracing::warn!(
        host,
        timed_out = error.is_timeout(),
        "an outbound request failed"
    );
    CapabilityError::Unavailable
}
