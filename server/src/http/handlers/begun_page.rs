use acloud_core::Cloud;
use acloud_plugins::BeginsSection;
use acloud_runtime::Caller;
use axum::http::Method;
use axum::http::request::Parts;
use laravel::http::HeaderMap;

use crate::http::{Failure, Result};
use crate::services::component_runtime::RuntimeFailure;
use crate::services::opening::read;
use crate::support::plugin_page::PageAnswer;

fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn app_of(address: &str) -> Option<&str> {
    let (_, rest) = address.split_once("://")?;
    let (_, path) = rest.split_once('/')?;
    path.strip_prefix("apps/")?.split(['/', '?', '#']).next()
}

fn is_opened_from_elsewhere(plugin: &str, headers: &HeaderMap) -> bool {
    text(headers, "sec-fetch-dest") == Some("document")
        && text(headers, "referer").is_some_and(|from| app_of(from) != Some(plugin))
}

async fn is_form(cloud: &Cloud, caller: &Caller, plugin: &str, address: &str) -> Result<bool> {
    let served = cloud.served.table(caller.scope.as_str()).await?;
    let Some(live) = served.begins.iter().find(|one| one.plugin_id == plugin) else {
        return Ok(false);
    };
    let sections = read::<BeginsSection>(&live.begins)?;
    Ok(sections.iter().any(|section| section.path == address))
}

pub(super) async fn held_back(
    cloud: &Cloud,
    caller: Caller,
    (plugin, rest): (&str, &str),
    parts: &Parts,
) -> Result<Caller> {
    if parts.method != Method::GET {
        return Ok(caller);
    }
    let address = match parts.uri.query() {
        Some(query) if !query.is_empty() => format!("/{rest}?{query}"),
        _ => format!("/{rest}"),
    };
    let is_held = parts.headers.contains_key("x-begun")
        || (is_opened_from_elsewhere(plugin, &parts.headers)
            && is_form(cloud, &caller, plugin, &address).await?);
    Ok(Caller {
        read_only: caller.read_only || is_held,
        ..caller
    })
}

pub(super) fn refused(
    caller: &Caller,
    (plugin, path): (&str, &str),
    answer: &std::result::Result<PageAnswer, RuntimeFailure>,
) -> Option<Failure> {
    use acloud_runtime::Error as Engine;

    let is_refused = matches!(
        answer,
        Ok(PageAnswer::Denied | PageAnswer::Failed)
            | Err(RuntimeFailure::Call(Engine::Denied(_) | Engine::Trap(_)))
    );
    if !caller.read_only || !is_refused {
        return None;
    }
    let path = path.escape_debug();
    tracing::warn!(
        target: "acloud::plugin",
        "a begun form only reads: GET /apps/{plugin}{path} failed before the person pressed or \
         typed anything. If this route stores something, move that behind the first press. \
         Marked read_only, it names the line that writes."
    );
    Some(Failure::from(laravel::abort(500)))
}

#[cfg(test)]
mod tests {
    use axum::http::Request;

    use super::is_opened_from_elsewhere;

    fn is_from_elsewhere(headers: &[(&str, &str)]) -> bool {
        let mut request = Request::builder();
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(()).expect("a request");
        is_opened_from_elsewhere("mail", request.headers())
    }

    #[test]
    fn a_tab_opened_out_of_another_place_is_told_from_the_app_itself_and_from_a_typed_address() {
        let from = |place: &'static str| [("sec-fetch-dest", "document"), ("referer", place)];

        assert!(is_from_elsewhere(&from(
            "https://cloud.example/apps/letters/3"
        )));
        assert!(is_from_elsewhere(&from("https://cloud.example/files")));
        assert!(!is_from_elsewhere(&from(
            "https://cloud.example/apps/mail/3"
        )));
        assert!(!is_from_elsewhere(
            &from("https://cloud.example/files")[..1]
        ));
        assert!(!is_from_elsewhere(
            &from("https://cloud.example/files")[1..]
        ));
    }
}
