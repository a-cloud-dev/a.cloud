use acloud_api::{AuditEventView, AuditPage, AuditSettings};
use acloud_core::Cloud;
use acloud_core::identity::{AuditFilter, Outcome};
use axum::body::Body;
use axum::http::{HeaderValue, header};
use axum::response::Response;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::Result;
use crate::identity::audit::{self, Actor, Object};
use crate::identity::login::Arrival;
use crate::support::Account;

const PAGE: i64 = 100;

#[laravel::query]
pub struct Search {
    #[default]
    actor: String,
    #[default]
    action: String,
    #[default]
    object: String,
    #[default]
    outcome: String,
    #[default]
    q: String,
    #[default]
    from: i64,
    #[default]
    to: i64,
    #[default]
    before: i64,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct Retention {
    #[validate(min_value(0).message("min_value::min"))]
    retention_days: i64,
}

const fn optional(value: i64) -> Option<i64> {
    if value > 0 { Some(value) } else { None }
}

fn text(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn filter_of(search: &Search) -> AuditFilter {
    AuditFilter {
        actor: text(&search.actor),
        action: text(&search.action),
        object: text(&search.object),
        outcome: text(&search.outcome),
        text: text(&search.q),
        from: optional(search.from),
        to: optional(search.to),
        before_id: optional(search.before),
    }
}

pub async fn export(
    Authenticated(account): Authenticated<Account>,
    Query(search): Query<Search>,
    cloud: Inject<Cloud>,
    request: Request,
) -> Result<Response> {
    let filter = AuditFilter {
        before_id: None,
        ..filter_of(&search)
    };
    let data = cloud.identity.audit.export_csv(&filter).await?;
    audit::record(
        &cloud,
        &Arrival::of(&request),
        Actor::known(account.user.id, &account.user.username),
        "admin.audit.export",
        Outcome::Ok,
        Object::none(),
        &[],
    )
    .await;
    let response = Response::builder()
        .header(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/csv; charset=utf-8"),
        )
        .header(
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"audit-log.csv\"",
        )
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .body(Body::from(data))
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(response)
}

pub async fn index(Query(search): Query<Search>, cloud: Inject<Cloud>) -> Result<Page> {
    let filter = filter_of(&search);
    let (for_page, for_settings) = (Cloud::clone(&cloud), Cloud::clone(&cloud));
    Ok(inertia::render(
        "admin/Audit",
        props! {
            page => inertia::lazy(async move || events(&for_page, &filter).await),
            settings => inertia::lazy(async move || settings(&for_settings).await),
        },
    ))
}

async fn events(cloud: &Cloud, filter: &AuditFilter) -> laravel::Result<AuditPage> {
    let rows = cloud.identity.audit.search(filter, PAGE + 1).await?;
    let has_more = rows.len() > usize::try_from(PAGE).unwrap_or(100);
    let events: Vec<AuditEventView> = rows
        .into_iter()
        .take(usize::try_from(PAGE).unwrap_or(100))
        .map(|row| AuditEventView {
            id: row.id,
            at: row.at,
            actor: row.actor_name,
            action: row.action,
            outcome: row.outcome,
            object_type: row.object_type,
            object_id: row.object_id,
            object_label: row.object_label,
            ip: row.ip,
            user_agent: row.user_agent,
            details: row.details.0,
        })
        .collect();

    Ok(AuditPage { events, has_more })
}

async fn settings(cloud: &Cloud) -> laravel::Result<AuditSettings> {
    Ok(AuditSettings {
        retention_days: cloud.identity.audit.retention_days().await?,
    })
}

pub async fn update_settings(
    cloud: Inject<Cloud>,
    Valid(input): Valid<Retention>,
) -> Result<Redirect> {
    cloud
        .identity
        .audit
        .set_retention_days(input.retention_days)
        .await?;

    Ok(Redirect::back())
}
