use acloud_base::audit::{Event, Outcome, append, text_details};
use serde_json::Value;
use sqlx::PgConnection;

pub(super) async fn record(
    tx: &mut PgConnection,
    actor: Option<i64>,
    action: &str,
    plugin: &str,
    details: Value,
) -> crate::Result<()> {
    let event = Event::new(actor, action, Outcome::Ok)
        .about("component", plugin, plugin)
        .with(text_details(details));
    append(tx, &[event]).await
}
