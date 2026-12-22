use acloud_core::plugins::ComponentPageRef;
use acloud_plugins::package::PageManifest;
use laravel::http::StatusCode;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;
use serde_json::Value;

use crate::http::{Failure, Result};

const ENCODED: [&str; 5] = ["%2e", "%2f", "%5c", "%25", "%00"];

#[derive(Debug, Default)]
pub struct ShownPage {
    pub name: String,
    pub props: String,
    pub file_count: usize,
}

#[derive(Debug)]
pub enum PageAnswer {
    Page(ShownPage),
    Redirect(String),
    Data(String),
    Done,
    Invalid(Vec<(String, String)>),
    NotFound,
    Denied,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Visit,
    Call,
}

#[derive(Serialize)]
pub struct PluginRef {
    id: String,
    #[serde(flatten)]
    manifest: PageManifest,
    digest: String,
    bundle: String,
}

impl PluginRef {
    pub fn new(id: &str, page: ComponentPageRef) -> Result<Self> {
        let manifest = serde_json::from_value(page.manifest)
            .map_err(|error| Failure::from(laravel::Error::new(500, error)))?;
        Ok(Self {
            id: id.to_owned(),
            manifest,
            bundle: format!("/apps/{id}/bundle/{}.js", page.bundle_digest),
            digest: page.bundle_digest,
        })
    }
}

pub fn address(plugin: &str, path: &str) -> Option<String> {
    let is_unsafe = |c: char| c.is_whitespace() || c.is_control() || c == '\\';
    if !path.starts_with('/') || path.starts_with("//") || path.chars().any(is_unsafe) {
        return None;
    }
    let route = path.split(['?', '#']).next().unwrap_or_default();
    let lower = route.to_ascii_lowercase();
    let climbs = route.split('/').any(|part| part == "." || part == "..");
    if climbs || ENCODED.iter().any(|code| lower.contains(code)) {
        return None;
    }
    let rest = path.strip_prefix('/').unwrap_or(path);
    if rest.is_empty() || rest.starts_with(['?', '#']) {
        return Some(format!("/apps/{plugin}{rest}"));
    }
    Some(format!("/apps/{plugin}/{rest}"))
}

pub fn respond(plugin: PluginRef, asked: Asked, answer: PageAnswer) -> Result<Response> {
    match answer {
        PageAnswer::Page(page) if asked == Asked::Visit => show(plugin, page),
        PageAnswer::Redirect(path) if asked == Asked::Visit => address(&plugin.id, &path)
            .map(|target| Redirect::to(&target).into_response())
            .ok_or_else(failed),
        PageAnswer::Data(value) if asked == Asked::Call => {
            Ok(Json(serde_json::json!({ "data": json(&value)? })).into_response())
        }
        PageAnswer::Done if asked == Asked::Call => Ok(StatusCode::NO_CONTENT.into_response()),
        PageAnswer::Done => Ok(Redirect::back().into_response()),
        PageAnswer::Invalid(failures) => Err(invalid(failures)),
        PageAnswer::NotFound => Err(Failure::from(laravel::abort(404))),
        PageAnswer::Denied => Err(Failure::from(laravel::abort(403))),
        PageAnswer::Page(_)
        | PageAnswer::Redirect(_)
        | PageAnswer::Data(_)
        | PageAnswer::Failed => Err(failed()),
    }
}

fn show(plugin: PluginRef, page: ShownPage) -> Result<Response> {
    if page.file_count > 0 {
        tracing::warn!(plugin = plugin.id, "files of pages are not served yet");
        return Err(failed());
    }
    let data = json(&page.props)?;
    Ok(inertia::render(
        "plugins/View",
        props! {
            plugin => inertia::always(plugin),
            view => inertia::always(page.name),
            data,
        },
    )
    .into_response())
}

fn failed() -> Failure {
    Failure::from(laravel::abort(500))
}

fn json(text: &str) -> Result<Value> {
    serde_json::from_str(text).map_err(|error| Failure::from(laravel::Error::new(500, error)))
}

fn invalid(failures: Vec<(String, String)>) -> Failure {
    let mut input = InvalidInput::new();
    for (field, reason) in failures {
        input.add(field, reason);
    }
    Failure::from(laravel::Error::from(input))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_redirect_stays_inside_the_plugin() {
        assert_eq!(address("notes", "/").as_deref(), Some("/apps/notes"));
        assert_eq!(
            address("notes", "/?page=2").as_deref(),
            Some("/apps/notes?page=2")
        );
        assert_eq!(address("notes", "/3").as_deref(), Some("/apps/notes/3"));
    }

    #[test]
    fn an_address_that_leaves_the_plugin_is_refused() {
        for path in [
            "",
            "3",
            "//other.example",
            "/..",
            "/../admin",
            "/a/./b",
            "/%2e%2e/admin",
            "/a%2Fb",
            "/a\\b",
            "/a b",
            "/a\nb",
        ] {
            assert_eq!(address("notes", path), None, "{path}");
        }
    }
}
