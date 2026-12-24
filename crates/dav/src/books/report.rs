use acloud_core::collections::Object;
use axum::body::Body;
use axum::response::Response;

use super::filters::{self, Report, card_matches, search_term};
use super::resolved::resolve;
use super::rows::{ObjectRow, parse_sync_token, sync_token};
use crate::error::DavError;
use crate::path::parse_destination;
use crate::propfind::Plan;
use crate::props::{Known, Prop};
use crate::render::{Ctx, wants_minimal};
use crate::state::Call;
use crate::xml::request::{PropfindKind, read_xml};
use crate::xml::write::escape_into;

const OBJECT_DEFAULTS: [Known; 5] = [
    Known::ResourceType,
    Known::ETag,
    Known::ContentLength,
    Known::ContentType,
    Known::LastModified,
];

fn plan_for(call: &Call, props: Vec<Prop>) -> Plan {
    let defaults = OBJECT_DEFAULTS.iter().copied().map(Prop::Known).collect();
    let kind = if props.is_empty() {
        PropfindKind::All
    } else {
        PropfindKind::Props(props)
    };
    Plan::new(kind, defaults, wants_minimal(call.headers()))
}

pub(crate) async fn handle(call: Call, body: Body) -> Result<Response, DavError> {
    let [uri] = call.route.segments.as_slice() else {
        return Err(DavError::method_not_allowed(
            "Reports run on an address book",
        ));
    };
    let xml = read_xml(call.headers(), body).await?;
    match filters::parse(xml.as_ref())? {
        Report::Multiget { props, hrefs } => {
            multiget(&call, uri, plan_for(&call, props), &hrefs).await
        }
        Report::Sync { props, token } => sync(&call, uri, plan_for(&call, props), &token).await,
        Report::CardQuery {
            props,
            filters,
            needs_all,
            limit,
        } => {
            card_query(
                &call,
                uri,
                plan_for(&call, props),
                &filters,
                needs_all,
                limit,
            )
            .await
        }
    }
}

async fn render(
    call: &Call,
    plan: &Plan,
    uri: &str,
    objects: &[&Object],
) -> Result<Response, DavError> {
    let instance = call.dav.instance().await?;
    let prefix = super::collection_href(call, uri);
    let mut multistatus = plan.multistatus(Ctx::new(instance, None), objects.len());
    for object in objects {
        multistatus.push(&ObjectRow::from_object(object, &prefix));
    }
    Ok(multistatus.finish())
}

async fn card_query(
    call: &Call,
    uri: &str,
    plan: Plan,
    filters: &[filters::CardFilter],
    needs_all: bool,
    limit: Option<usize>,
) -> Result<Response, DavError> {
    let term = search_term(filters, needs_all);
    let access = resolve(call, uri).await?;
    let candidates = call
        .cloud()
        .collections
        .search(access.owner, &access.uri, term.as_deref())
        .await?;
    let kept: Vec<&Object> = candidates
        .iter()
        .filter(|object| card_matches(&object.data, filters, needs_all))
        .take(limit.unwrap_or(usize::MAX))
        .collect();
    render(call, &plan, uri, &kept).await
}

fn object_uri_of(call: &Call, uri: &str, href: &str) -> Option<String> {
    let route = parse_destination(href, call.header("host")).ok()?;
    let same_place = route.area == call.route.area && route.is_owned_by(&call.user);
    match (same_place, route.segments.as_slice()) {
        (true, [collection, object]) if collection == uri => Some(object.clone()),
        _ => None,
    }
}

async fn multiget(
    call: &Call,
    uri: &str,
    plan: Plan,
    hrefs: &[String],
) -> Result<Response, DavError> {
    let wanted: Vec<(String, Option<String>)> = hrefs
        .iter()
        .map(|href| (href.clone(), object_uri_of(call, uri, href)))
        .collect();
    let names: Vec<String> = wanted.iter().filter_map(|(_, name)| name.clone()).collect();
    let access = resolve(call, uri).await?;
    let found = call
        .cloud()
        .collections
        .multiget(access.owner, &access.uri, &names)
        .await?;
    let instance = call.dav.instance().await?;
    let prefix = super::collection_href(call, uri);
    let mut multistatus = plan.multistatus(Ctx::new(instance, None), hrefs.len());
    for (href, name) in &wanted {
        match name
            .as_ref()
            .and_then(|name| found.iter().find(|object| &object.uri == name))
        {
            Some(object) => multistatus.push(&ObjectRow::from_object(object, &prefix)),
            None => multistatus.push_status(href, "404 Not Found"),
        }
    }
    Ok(multistatus.finish())
}

fn token_tail(seq: i64) -> String {
    let mut tail = String::from("<d:sync-token>");
    escape_into(&mut tail, &sync_token(seq));
    tail.push_str("</d:sync-token>");
    tail
}

async fn sync(call: &Call, uri: &str, plan: Plan, token: &str) -> Result<Response, DavError> {
    let since = parse_sync_token(token)
        .ok_or_else(|| DavError::forbidden("The sync token is not valid (valid-sync-token)"))?;
    let access = resolve(call, uri).await?;
    let changes = call
        .cloud()
        .collections
        .changes_since(access.owner, &access.uri, since)
        .await
        .map_err(|error| match error {
            acloud_core::Error::Invalid { .. } => {
                DavError::forbidden("The sync token is not valid (valid-sync-token)")
            }
            other => other.into(),
        })?;
    let live: Vec<String> = changes
        .changed
        .iter()
        .filter(|change| !change.is_deleted)
        .map(|change| change.uri.clone())
        .collect();
    let objects = call
        .cloud()
        .collections
        .multiget(access.owner, &access.uri, &live)
        .await?;
    let instance = call.dav.instance().await?;
    let prefix = super::collection_href(call, uri);
    let mut multistatus = plan.multistatus(Ctx::new(instance, None), changes.changed.len());
    for change in &changes.changed {
        let live_object = objects.iter().find(|object| object.uri == change.uri);
        match live_object {
            Some(object) => multistatus.push(&ObjectRow::from_object(object, &prefix)),
            None => {
                let mut href = prefix.clone();
                crate::path::encode_segment(&mut href, &change.uri);
                multistatus.push_status(&href, "404 Not Found");
            }
        }
    }
    Ok(multistatus.finish_with(&token_tail(changes.token)))
}
