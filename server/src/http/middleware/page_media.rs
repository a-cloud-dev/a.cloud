use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use laravel::http::header::{HeaderName, HeaderValue};
use laravel::http::{Method, Next, Request, Response, StatusCode, middleware};
use laravel::inertia;
use laravel::prelude::Session;

use crate::config::CallsConfig;

const DOCUMENT_HEADER: &str = "x-page-media";
const CALL_RUNNING: &str = "kept";
const INERTIA_HEADER: &str = "x-inertia";
const INERTIA_LOCATION: &str = "x-inertia-location";

#[derive(Clone, Debug, Default)]
pub struct PageMedia(Arc<AtomicBool>);

pub fn require_media(media: Option<&PageMedia>) -> laravel::Result<()> {
    if let Some(media) = media {
        media.require();
        inertia::share("needsMedia", true)?;
    }
    Ok(())
}

impl PageMedia {
    pub fn is_needed(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    fn require(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[middleware]
pub async fn needs_media(request: Request, next: Next) -> laravel::Result<Response> {
    if laravel::config().section::<CallsConfig>().enabled() {
        require_media(request.extension::<PageMedia>())?;
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn reload_when_media_changes(session: Session, request: Request, next: Next) -> Response {
    let is_visit = request.method() == Method::GET && request.header(INERTIA_HEADER).is_some();
    let document_has_media = request.header(DOCUMENT_HEADER).is_some();
    let has_running_call = request
        .header(DOCUMENT_HEADER)
        .is_some_and(|value| value == CALL_RUNNING);
    let media = request.extension::<PageMedia>().cloned();
    let target = super::csp::request_target(&request);

    let response = next.run(request).await;
    let is_page = response.status().is_success() && response.headers().contains_key(INERTIA_HEADER);
    let page_has_media = media.is_some_and(|media| media.is_needed());
    let is_tightening = document_has_media && !page_has_media;
    if !is_visit
        || !is_page
        || document_has_media == page_has_media
        || (has_running_call && is_tightening)
    {
        return response;
    }

    session.reflash();
    full_load(&target)
}

pub(super) fn full_load(target: &str) -> Response {
    let mut response = Response::new((StatusCode::CONFLICT, ""));
    if let Ok(value) = HeaderValue::from_str(target) {
        response
            .headers_mut()
            .insert(HeaderName::from_static(INERTIA_LOCATION), value);
    }

    response
}
