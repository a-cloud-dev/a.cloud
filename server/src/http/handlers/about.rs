use acloud_api::AboutView;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use laravel::config::Section;
use laravel::inertia::{self, Page, props};

use crate::config::CloudConfig;

const LICENCES: &str = include_str!("../../../../THIRD-PARTY-LICENCES.txt");

pub async fn show(config: Section<CloudConfig>) -> Page {
    let about = AboutView {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        source_url: config.source_url.clone(),
    };
    inertia::render("About", props! { about })
}

pub async fn licences() -> Response {
    (
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain; charset=utf-8"),
            ),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=3600"),
            ),
        ],
        LICENCES,
    )
        .into_response()
}
