use acloud_base::audit::{Event, Outcome, append, text_details};
use acloud_people::{Administrator, By};
use serde_json::Value;
use sqlx::PgConnection;

pub async fn record(
    tx: &mut PgConnection,
    actor: Option<i64>,
    action: &str,
    plugin: &str,
    details: Value,
) -> acloud_base::Result<()> {
    let event = Event::new(actor, action, Outcome::Ok);
    of_app(tx, event, plugin, details).await
}

pub async fn record_by(
    tx: &mut PgConnection,
    by: Administrator<'_>,
    action: &str,
    plugin: &str,
    details: Value,
) -> acloud_base::Result<()> {
    of_app(tx, by.event(action), plugin, details).await
}

pub async fn record_from(
    tx: &mut PgConnection,
    by: &By<'_>,
    action: &str,
    plugin: &str,
    details: Value,
) -> acloud_base::Result<()> {
    of_app(tx, by.event(action, Outcome::Ok), plugin, details).await
}

pub(crate) fn app_event(actor: Option<i64>, action: &str, plugin: &str, details: Value) -> Event {
    about_app(Event::new(actor, action, Outcome::Ok), plugin, details)
}

fn about_app(event: Event, plugin: &str, details: Value) -> Event {
    event
        .about("component", plugin, plugin)
        .with(text_details(details))
}

async fn of_app(
    tx: &mut PgConnection,
    event: Event,
    plugin: &str,
    details: Value,
) -> acloud_base::Result<()> {
    append(tx, &[about_app(event, plugin, details)]).await
}
