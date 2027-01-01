mod body;
mod discovery;
mod places;
mod reply;
mod rules;
mod upload;

use acloud_platform::Host;
use std::sync::Arc;
use std::time::Duration;

use acloud_apps::{DEFAULT_COMPONENT_SCOPE, ServedPath};
use acloud_core::Cloud;
use acloud_plugins::served::{DAV_ROOT, could_be_claimed, normalise};
use acloud_rights::zones::ClientAddress;
use acloud_rights::zones::resolve_trust;
use acloud_runtime::{Caller, Identity, Scope, TenantId, Zone};
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use laravel::Application;

use self::places::Places;
use crate::config::ClusterConfig;
use crate::http::app_answer;
use crate::services::component_runtime::{Content, Engine, Flight, ServedReply, ServedRequest};

const BODY_DEADLINE: Duration = Duration::from_secs(10 * 60);
const UNKNOWN_CLIENT: &str = "unknown";
const METHODS: &str = "OPTIONS, GET, HEAD, DELETE, PROPFIND, PUT, PROPPATCH, COPY, MOVE, REPORT, MKCOL, MKCALENDAR, LOCK, UNLOCK";
const METHODS_WITH_POST: &str = "OPTIONS, GET, HEAD, POST, DELETE, PROPFIND, PUT, PROPPATCH, COPY, MOVE, REPORT, MKCOL, MKCALENDAR, LOCK, UNLOCK";
const COMPLIANCE: &str = "1, 3";

pub(super) struct Served {
    app: Application,
    cloud: Cloud,
    places: Places,
}

impl Served {
    pub(super) fn new(app: &Application, cloud: &Cloud) -> Arc<Self> {
        Arc::new(Self {
            app: app.clone(),
            cloud: cloud.clone(),
            places: Places::default(),
        })
    }
}

pub(super) async fn answer(
    State(served): State<Arc<Served>>,
    request: Request,
    next: Next,
) -> Response {
    let raw = request.uri().path().to_owned();
    let Some(path) = normalise(&raw).filter(|path| could_be_claimed(path)) else {
        return next.run(request).await;
    };
    let table = served.cloud.served.table(DEFAULT_COMPONENT_SCOPE);
    let claim = match table.await.map(|table| table.find(&path).cloned()) {
        Ok(Some(claim)) => claim,
        Ok(None) => return next.run(request).await,
        Err(error) => return reply::refused(reply::core_status(error)),
    };
    let (parts, body) = request.into_parts();
    let gate = served
        .app
        .scope(async || served.before_the_app(&claim, &path, &parts).await);
    match gate.await {
        Ok(Gate::Answered(response)) => response,
        Ok(Gate::Withdrawn) => next.run(Request::from_parts(parts, body)).await,
        Ok(Gate::App(visit)) => {
            let path = rules::with_slash(path, &raw);
            let answered = served
                .app
                .scope(async || served.hand_over(*visit, path, &parts, body).await)
                .await;
            answered.unwrap_or_else(reply::refused)
        }
        Err(status) => reply::not_entered(status, &parts.headers),
    }
}

enum Gate {
    Answered(Response),
    Withdrawn,
    App(Box<Visit>),
}

struct Visit {
    claim: ServedPath,
    person: i64,
    caller: Caller,
}

impl Served {
    async fn before_the_app(
        &self,
        claim: &ServedPath,
        path: &str,
        parts: &Parts,
    ) -> Result<Gate, StatusCode> {
        if rules::asked_by_a_browser_on_its_own(&parts.headers) {
            return Err(StatusCode::FORBIDDEN);
        }
        if let Some(target) = &claim.redirect {
            return Ok(Gate::Answered(reply::moved(target)));
        }
        if parts.method == Method::OPTIONS && claim.claim.starts_with(DAV_ROOT) {
            return self.options(claim).await.map(Gate::Answered);
        }
        let (person, caller) = self.sign_in(&claim.plugin, parts).await?;
        let fresh = self.cloud.served.fresh(DEFAULT_COMPONENT_SCOPE);
        let now = fresh.await.map_err(reply::core_status)?;
        Ok(match now.find(path) {
            Some(claim) => Gate::App(Box::new(Visit {
                claim: claim.clone(),
                person,
                caller,
            })),
            None => Gate::Withdrawn,
        })
    }

    async fn hand_over(
        &self,
        visit: Visit,
        path: String,
        parts: &Parts,
        body: Body,
    ) -> Result<Response, StatusCode> {
        let Visit {
            claim,
            person,
            caller,
        } = visit;
        let destination = rules::destination(&parts.headers, &claim.claim)?;
        let runtime = self.app.resolve::<Engine>().await;
        let flight = runtime.flight().await.map_err(reply::runtime_status)?;
        if !flight.may_serve(&claim.plugin, &caller).await {
            return Err(StatusCode::FORBIDDEN);
        }
        let _place = self
            .places
            .take(person)
            .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
        let asked = asked(parts, path, destination);
        let host = self.app.resolve::<Host>().await;
        let apps = (&flight, &*host);
        let answered = relay(apps, &claim.plugin, caller.clone(), asked, body).await?;
        let location = self.own_location(&claim.plugin, &answered.headers).await?;
        let by = (&*host, &caller, person);
        let body = app_answer::body(&self.cloud, by, &claim.plugin, answered.body).await?;
        Ok(reply::built(
            answered.status,
            answered.headers,
            location,
            body,
        ))
    }

    async fn sign_in(&self, plugin: &str, parts: &Parts) -> Result<(i64, Caller), StatusCode> {
        let (login, secret) = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(basic)
            .ok_or(StatusCode::UNAUTHORIZED)?;
        let client = parts.extensions.get::<ClientAddress>();
        let address = client.map_or(UNKNOWN_CLIENT, |client| client.0.as_str());
        let (user, _) = self
            .cloud
            .tokens
            .authenticate_for_path_of(plugin, &login, &secret, address)
            .await
            .map_err(reply::core_status)?;
        Ok((user.id, self.caller(parts, user.id).await?))
    }

    async fn caller(&self, parts: &Parts, user: i64) -> Result<Caller, StatusCode> {
        let client = parts.extensions.get::<ClientAddress>();
        let address = client.map_or(UNKNOWN_CLIENT, |client| client.0.as_str());
        let cluster = self.app.config().section::<ClusterConfig>();
        let snapshot = self
            .cloud
            .access
            .snapshot()
            .await
            .map_err(reply::core_status)?;
        let forwarded = cluster
            .trust_zone_header
            .then(|| parts.headers.get(cluster.zone_header.as_str()))
            .flatten()
            .and_then(|value| value.to_str().ok());
        let trust = resolve_trust(
            &snapshot,
            cluster.effective_zone().as_deref(),
            forwarded,
            address.parse().ok(),
        );
        Ok(Caller {
            scope: Scope::new(DEFAULT_COMPONENT_SCOPE),
            tenant: TenantId::new(DEFAULT_COMPONENT_SCOPE),
            zone: Zone::new(trust.zone_id.as_str()),
            identity: Identity::User(user.to_string().into()),
            read_only: false,
            is_guest: false,
            address: None,
            by_hand: None,
            agent_key: None,
            is_unattended: false,
        })
    }

    async fn options(&self, claim: &ServedPath) -> Result<Response, StatusCode> {
        let table = self
            .cloud
            .served
            .table(DEFAULT_COMPONENT_SCOPE)
            .await
            .map_err(reply::core_status)?;
        let dav = std::iter::once(COMPLIANCE.to_owned())
            .chain(table.compliance.iter().cloned())
            .collect::<Vec<_>>()
            .join(", ");
        let dav = HeaderValue::try_from(dav).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let methods = if claim.post {
            METHODS_WITH_POST
        } else {
            METHODS
        };
        Ok(reply::allowed(dav, methods))
    }

    async fn own_location(
        &self,
        plugin: &str,
        headers: &[(String, String)],
    ) -> Result<Option<String>, StatusCode> {
        let Some((_, value)) = headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("location"))
        else {
            return Ok(None);
        };
        let Some(path) = normalise(value).filter(|path| could_be_claimed(path)) else {
            return Ok(None);
        };
        let table = self
            .cloud
            .served
            .table(DEFAULT_COMPONENT_SCOPE)
            .await
            .map_err(reply::core_status)?;
        Ok(table
            .find(&path)
            .filter(|claim| claim.plugin == plugin)
            .map(|_| value.clone()))
    }
}

fn asked(parts: &Parts, path: String, destination: Option<(String, String)>) -> ServedRequest {
    ServedRequest {
        method: parts.method.as_str().to_owned(),
        path,
        query: parts.uri.query().unwrap_or_default().to_owned(),
        headers: rules::forwarded(&parts.headers)
            .into_iter()
            .chain(destination)
            .collect(),
        body: Content::Text(String::new()),
    }
}

async fn relay(
    (flight, host): (&Flight, &Host),
    plugin: &str,
    caller: Caller,
    asked: ServedRequest,
    body: Body,
) -> Result<ServedReply, StatusCode> {
    let media_type = asked
        .headers
        .iter()
        .find(|(name, _)| name == "content-type")
        .map_or("application/octet-stream", |(_, value)| value.as_str());
    let taking = body::take(body, media_type, plugin, (host, &caller));
    let (content, upload) = tokio::time::timeout(BODY_DEADLINE, taking)
        .await
        .map_err(|_| StatusCode::REQUEST_TIMEOUT)??;
    let asked = ServedRequest {
        body: content,
        ..asked
    };
    let answered = flight.serve(plugin, caller.clone(), asked).await;
    if let Some(upload) = upload {
        upload.release().await;
    }
    answered.map_err(reply::runtime_status)
}

fn basic(header: &str) -> Option<(String, String)> {
    let (scheme, encoded) = header.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    let text = String::from_utf8(STANDARD.decode(encoded.trim()).ok()?).ok()?;
    let (login, secret) = text.split_once(':')?;
    (!login.is_empty()).then(|| (login.to_owned(), secret.to_owned()))
}
