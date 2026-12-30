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

async fn forms(cloud: &Cloud, caller: &Caller, plugin: &str) -> Result<Vec<String>> {
    let served = cloud.served.table(caller.scope.as_str()).await?;
    let Some(live) = served.begins.iter().find(|one| one.plugin_id == plugin) else {
        return Ok(Vec::new());
    };
    let sections = read::<BeginsSection>(&live.begins)?;
    Ok(sections.into_iter().map(|section| section.path).collect())
}

fn route_of(address: &str) -> &str {
    address.split(['?', '#']).next().unwrap_or_default()
}

fn named(plugin: &str, path: &str, forms: &[String]) -> String {
    let form = forms
        .iter()
        .map(|form| route_of(form))
        .find(|form| *form == route_of(path));
    form.map_or_else(
        || format!("a GET of /apps/{plugin} that is not its form"),
        |form| format!("GET /apps/{plugin}{form}"),
    )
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
            && forms(cloud, &caller, plugin).await?.contains(&address));
    Ok(Caller {
        read_only: caller.read_only || is_held,
        ..caller
    })
}

pub(super) async fn refused(
    cloud: &Cloud,
    caller: &Caller,
    (plugin, path): (&str, &str),
    answer: &std::result::Result<PageAnswer, RuntimeFailure>,
) -> Result<Option<Failure>> {
    use acloud_runtime::Error as Engine;

    let is_refused = matches!(
        answer,
        Ok(PageAnswer::Denied | PageAnswer::Failed)
            | Err(RuntimeFailure::Call(Engine::Denied(_) | Engine::Trap(_)))
    );
    if !caller.read_only || !is_refused {
        return Ok(None);
    }
    let named = named(plugin, path, &forms(cloud, caller, plugin).await?);
    tracing::warn!(
        target: "acloud::plugin",
        "a begun form only reads: {named} failed before the person pressed or \
         typed anything. If this route stores something, move that behind the first press. \
         Marked read_only, it names the line that writes."
    );
    Ok(Some(Failure::from(laravel::abort(500))))
}

#[cfg(test)]
mod tests {
    use axum::http::Request;

    use super::{is_opened_from_elsewhere, named};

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

    #[test]
    fn the_log_names_a_declared_form_and_never_the_page_of_a_person() {
        let forms = ["/new".to_owned(), "/?compose=new".to_owned()];

        assert_eq!(
            named("mail", "/new?to=ada@example.org", &forms),
            "GET /apps/mail/new"
        );
        assert_eq!(named("mail", "/", &forms), "GET /apps/mail/");
        for path in ["/people/ada@example.org", "/new/7"] {
            assert_eq!(
                named("mail", path, &forms),
                "a GET of /apps/mail that is not its form"
            );
        }
    }
}
