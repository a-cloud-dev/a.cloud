use std::future::Future;
use std::time::Duration;

use acloud_api::{InstallationState, InstallationView, StorePreparingView};
use acloud_catalog::Catalog;
use acloud_core::Cloud;
use acloud_runtime::Absence;
use axum::http::{HeaderMap, StatusCode, header};
use laravel::http::{IntoResponse, Response};
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::http::Result;
use crate::services::component_runtime::{
    Asked, Installation, Installations, Outcome, Verdict, delivered, shown_to, within,
};

const BROWSER_WAIT: Duration = Duration::from_secs(2);
const CALLER_WAIT: Duration = Duration::from_secs(540);
const RETRY_SECONDS: &str = "2";

pub(crate) async fn prepared(
    headers: &HeaderMap,
    asked: Asked,
    work: impl Future<Output = Verdict> + Send + 'static,
) -> Result<Response> {
    let installations = laravel::resolve::<Installations>().await?;
    let cloud = laravel::resolve::<Cloud>().await?;
    let here = installations.join_or_start(&cloud, &asked, work).await?;
    let is_browser = headers.contains_key("x-inertia");
    let wait = patience(headers, is_browser);
    let Some(verdict) = within(&cloud, &asked.app, here, wait).await? else {
        return Ok(if is_browser {
            Redirect::back().into_response()
        } else {
            still_preparing()
        });
    };
    delivered(&cloud, &asked).await?;
    Ok(match verdict? {
        Outcome::Installed => Redirect::back().into_response(),
        Outcome::Confirm(offer) => (StatusCode::CONFLICT, Json((*offer).clone())).into_response(),
    })
}

pub(crate) async fn shown(actor: i64, found: &Catalog) -> Result<Vec<InstallationView>> {
    let asked = shown_to(&*laravel::resolve::<Cloud>().await?, actor).await?;
    let started = found
        .apps
        .iter()
        .filter(|app| {
            app.absence == Some(Absence::Preparing) && asked.iter().all(|known| known.app != app.id)
        })
        .map(|app| Installation {
            app: app.id.clone(),
            name: app.card(&found.language).name,
            verdict: None,
        })
        .collect::<Vec<_>>();
    Ok(asked
        .into_iter()
        .chain(started)
        .map(|installation| view(installation, found))
        .collect())
}

fn patience(headers: &HeaderMap, is_browser: bool) -> Duration {
    let asked = headers
        .get("prefer")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("wait="))
        .and_then(|seconds| seconds.parse().ok())
        .map(Duration::from_secs);
    let longest = if is_browser {
        BROWSER_WAIT
    } else {
        CALLER_WAIT
    };
    asked.map_or(longest, |wait| wait.min(longest))
}

fn still_preparing() -> Response {
    let body = StorePreparingView {
        preparing: true,
        message: "The app is still being prepared. Ask again to wait for it.".to_owned(),
    };
    let mut response = (StatusCode::SERVICE_UNAVAILABLE, Json(body)).into_response();
    response.headers_mut().insert(
        header::RETRY_AFTER,
        header::HeaderValue::from_static(RETRY_SECONDS),
    );
    response
}

fn view(installation: Installation, found: &Catalog) -> InstallationView {
    let (state, reason) = match installation.verdict {
        None => (InstallationState::Preparing, None),
        Some(Ok(Outcome::Installed)) => (InstallationState::Installed, None),
        Some(Ok(Outcome::Confirm(offer))) => (InstallationState::Changed, offer.blocked.clone()),
        Some(Err(error)) => (InstallationState::Refused, reason_of(&error)),
    };
    let app = found.app(&installation.app);
    let needs = match (state, app) {
        (InstallationState::Installed, Some(app)) => app.missing_settings(&found.language),
        _ => Vec::new(),
    };
    InstallationView {
        needs,
        id: installation.app,
        name: installation.name,
        state,
        reason,
    }
}

fn reason_of(error: &laravel::Error) -> Option<String> {
    if let Some(invalid) = error.downcast_ref::<InvalidInput>() {
        return Some(invalid.to_string());
    }
    (!error.status().is_server_error()).then(|| error.to_string())
}
