mod body;
mod discovery;
mod places;
mod reply;
mod rules;

use std::sync::Arc;
use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::access::resolve_trust;
use acloud_core::plugins::{DEFAULT_COMPONENT_SCOPE, ServedPath};
use acloud_dav::ClientAddress;
use acloud_plugins::served::{DAV_ROOT, could_be_claimed, normalise};
use acloud_runtime::{Caller, Identity, Scope, TenantId, Zone};
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::Application;

use self::places::Places;
use crate::config::ClusterConfig;
use crate::services::component_runtime::{
    ComponentRuntime, Content, Flight, ServedReply, ServedRequest,
};

const BODY_DEADLINE: Duration = Duration::from_secs(10 * 60);
const UNKNOWN_CLIENT: &str = "unknown";
const METHODS: &str = "OPTIONS, GET, HEAD, DELETE, PROPFIND, PUT, PROPPATCH, COPY, MOVE, REPORT, MKCOL, MKCALENDAR, LOCK, UNLOCK";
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
    let claim = served
        .cloud
        .plugins
        .served_path(DEFAULT_COMPONENT_SCOPE, &path)
        .await;
    match claim {
        Ok(None) => next.run(request).await,
        Ok(Some(claim)) => {
            let path = rules::with_slash(path, &raw);
            let answered = served
                .app
                .scope(async || served.hand_over(claim, path, request).await)
                .await;
            answered.unwrap_or_else(reply::refused)
        }
        Err(error) => {
            tracing::error!(%error, "cannot look up a served path");
            reply::refused(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

impl Served {
    async fn hand_over(
        &self,
        claim: ServedPath,
        path: String,
        request: Request,
    ) -> Result<Response, StatusCode> {
        let (parts, body) = request.into_parts();
        if rules::asked_by_a_browser_on_its_own(&parts.headers) {
            return Err(StatusCode::FORBIDDEN);
        }
        if let Some(target) = &claim.redirect {
            return Ok(reply::moved(target));
        }
        if parts.method == Method::OPTIONS && claim.claim.starts_with(DAV_ROOT) {
            return self.options().await;
        }
        let (person, caller) = self.sign_in(&parts).await?;
        let destination = rules::destination(&parts.headers, &claim.claim)?;
        let runtime = self.app.resolve::<ComponentRuntime>().await;
        let flight = runtime.flight().await.map_err(reply::runtime_status)?;
        if !flight.may_serve(&claim.plugin, &caller).await {
            return Err(StatusCode::FORBIDDEN);
        }
        let _place = self
            .places
            .take(person)
            .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
        let asked = asked(&parts, path, destination);
        let answered = relay(&flight, &claim.plugin, caller.clone(), asked, body).await?;
        let location = self.own_location(&claim.plugin, &answered.headers).await?;
        let by = (&flight, &caller);
        let body = reply::body(&self.cloud, by, &claim.plugin, answered.body).await?;
        Ok(reply::built(
            answered.status,
            answered.headers,
            location,
            body,
        ))
    }

    async fn sign_in(&self, parts: &Parts) -> Result<(i64, Caller), StatusCode> {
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
            .authenticate_app_token(&login, &secret, address)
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
        })
    }

    async fn options(&self) -> Result<Response, StatusCode> {
        let words = self
            .cloud
            .plugins
            .compliance_words(DEFAULT_COMPONENT_SCOPE)
            .await
            .map_err(reply::core_status)?;
        let dav = std::iter::once(COMPLIANCE.to_owned())
            .chain(words)
            .collect::<Vec<_>>()
            .join(", ");
        let dav = HeaderValue::try_from(dav).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        Ok(reply::allowed(dav, METHODS))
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
        let claim = self
            .cloud
            .plugins
            .served_path(DEFAULT_COMPONENT_SCOPE, &path)
            .await
            .map_err(reply::core_status)?;
        Ok(claim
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
    flight: &Flight,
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
    let taking = body::take(body, media_type, plugin, (flight, &caller));
    let content = tokio::time::timeout(BODY_DEADLINE, taking)
        .await
        .map_err(|_| StatusCode::REQUEST_TIMEOUT)??;
    let uploaded = match &content {
        Content::Blob(blob) => Some(blob.id.clone()),
        Content::Text(_) | Content::Bytes(_) => None,
    };
    let asked = ServedRequest {
        body: content,
        ..asked
    };
    let answered = flight.serve(plugin, caller.clone(), asked).await;
    if let Some(id) = uploaded
        && let Err(error) = flight.discard_upload(plugin, &caller, &id).await
    {
        tracing::warn!(%error, "cannot discard the body of a served request");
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
