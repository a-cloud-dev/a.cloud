use crate::{ApprovedServer, Secret};
use acloud_outbound::{Client, Refused};
use acloud_rights::Error as CapabilityError;
use acloud_runtime::Val;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, COOKIE, HeaderMap, HeaderValue, LOCATION};
use reqwest::{Method, Response, StatusCode, Url};
use url::Host;

use super::request::{Body, HeaderText, MAX_BODY, Request};
use super::servers::{Allowed, Reached, Right, while_allowed};
use super::{Exchange, Gateway};

const MAX_REDIRECTS: usize = 5;
const CHUNK: u32 = 1024 * 1024;

type Outcome<T> = Result<T, CapabilityError>;

struct Route {
    client: Client,
    allowed: Allowed,
}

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

    async fn route(&self, exchange: &Exchange<'_>, target: &Target) -> Outcome<Route> {
        let proof = exchange.capabilities.proof();
        let seen = proof.revision();
        let server = exchange
            .capabilities
            .servers
            .at(exchange.invocation, &target.host, target.port)
            .await?;
        if let Some(server) = server {
            let client =
                self.servers
                    .client_of((&self.outbound, proof), (&server, target.port), seen)?;
            let reached = Reached::Entered(server);
            return Ok(Route {
                client,
                allowed: Allowed { reached, seen },
            });
        }
        if target.port != self.outbound.port {
            return Err(CapabilityError::Denied);
        }
        let rights = exchange.capabilities.rights();
        rights
            .require_host(exchange.invocation, &target.host)
            .await?;
        Ok(Route {
            client: self.servers.public((&self.outbound, proof), seen)?,
            allowed: Allowed {
                reached: Reached::Public(target.host.clone()),
                seen,
            },
        })
    }

    async fn headers(
        &self,
        exchange: &Exchange<'_>,
        (host, is_entered): (&str, bool),
        wanted: &[(reqwest::header::HeaderName, HeaderText)],
    ) -> Outcome<HeaderMap> {
        let is_plain = |(_, content): &(_, _)| matches!(content, HeaderText::Plain(_));
        if !wanted.iter().all(is_plain) {
            let secrets = &exchange.capabilities.secrets;
            secrets.require_not_withdrawn(exchange.invocation).await?;
        }
        let mut headers = HeaderMap::new();
        for (name, content) in wanted {
            let (secret, prefix) = match content {
                HeaderText::Plain(plain) => {
                    let value = HeaderValue::from_str(plain).map_err(|_| invalid("header"))?;
                    headers.append(name, value);
                    continue;
                }
                HeaderText::Secret(of) => (self.kept(exchange, of, host).await?, ""),
                HeaderText::Bearer(of) => (self.kept(exchange, of, host).await?, "Bearer "),
                HeaderText::Signed { name, claims } => {
                    let pass = exchange
                        .capabilities
                        .secrets
                        .signed_for(exchange.invocation, (name, claims), (host, is_entered))
                        .await?;
                    (pass, "Bearer ")
                }
            };
            let mut value = HeaderValue::from_str(&format!("{prefix}{}", secret.reveal()))
                .map_err(|_| invalid("this secret cannot be a header"))?;
            value.set_sensitive(true);
            headers.append(name, value);
        }
        Ok(headers)
    }

    async fn kept(&self, exchange: &Exchange<'_>, name: &str, host: &str) -> Outcome<Secret> {
        exchange
            .capabilities
            .secrets
            .open(exchange.invocation, name, host)
            .await
    }

    async fn payload(&self, exchange: &Exchange<'_>, body: &Body) -> Outcome<Vec<u8>> {
        let id = match body {
            Body::Empty => return Ok(Vec::new()),
            Body::Bytes(bytes) => return Ok(bytes.clone()),
            Body::Blob(id) => id,
        };
        let (capabilities, invocation) = (exchange.capabilities, exchange.invocation);
        let found = capabilities
            .blobs
            .find(invocation, id, exchange.blobs)
            .await?;
        if found.size > MAX_BODY as u64 {
            return Err(CapabilityError::Limit("a request is 32 MiB at most".into()));
        }
        let mut content = Vec::new();
        while (content.len() as u64) < found.size {
            let range = (content.len() as u64, CHUNK);
            let part = capabilities
                .blobs
                .read(invocation, id, range, exchange.blobs)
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
    ) -> Outcome<(Response, Allowed)> {
        self.admit(exchange.invocation, exchange.used)?;
        let route = self.route(exchange, target).await?;
        let entered = route.allowed.reached.entered();
        let authority = entered.map_or_else(|| target.host.clone(), ApprovedServer::authority);
        let to = (authority.as_str(), entered.is_some());
        let headers = self.headers(exchange, to, &request.headers).await?;
        let mut outgoing = route
            .client
            .request(request.method.clone(), target.url.as_str())
            .map_err(|_| CapabilityError::Denied)?
            .headers(headers);
        if !body.is_empty() {
            outgoing = outgoing.body(body.to_vec());
        }
        let right = Right {
            capabilities: exchange.capabilities,
            invocation: exchange.invocation,
            allowed: &route.allowed,
        };
        let response = while_allowed(right, async {
            outgoing
                .send()
                .await
                .map_err(|error| failed(&target.host, &error))
        })
        .await?;
        let is_inside = entered.is_some_and(|server| server.in_network);
        let reached: Vec<_> = response.remote_addr().iter().map(|at| at.ip()).collect();
        let is_allowed = self.outbound.allows(is_inside, &reached).await;
        let is_allowed = is_allowed.map_err(|error| {
            tracing::warn!(%error, "the networks of this server cannot be read");
            CapabilityError::Unavailable
        })?;
        if is_allowed {
            Ok((response, route.allowed))
        } else {
            Err(CapabilityError::Denied)
        }
    }

    async fn follow(&self, exchange: &mut Exchange<'_>, mut request: Request) -> Outcome<Val> {
        let first = Url::parse(&request.url).map_err(|_| invalid("not an address"))?;
        let mut target = self.target(first)?;
        let mut body = self.payload(exchange, &request.body).await?;
        for _ in 0..=MAX_REDIRECTS {
            let (response, allowed) = self.hop(exchange, &target, &request, &body).await?;
            let Some(next) = redirected(&response, &target.url)? else {
                return self.answer(exchange, &target.url, response, &allowed).await;
            };
            let next = self.target(next)?;
            if (&next.host, next.port) != (&target.host, target.port) {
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
        if found.downcast_ref::<Refused>() == Some(&Refused::Inside) {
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
