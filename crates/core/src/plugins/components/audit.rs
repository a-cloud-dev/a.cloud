use acloud_base::audit::{Event, Outcome, append, text_details};
use acloud_people::Administrator;
use serde_json::Value;
use sqlx::PgConnection;

pub(super) async fn record(
    tx: &mut PgConnection,
    by: Administrator,
    action: &str,
    object: &str,
    details: Value,
) -> crate::Result<()> {
    let event = Event::new(by.id(), action, Outcome::Ok)
        .about("component", object, object)
        .with(text_details(details));
    append(tx, &[event]).await
}
