use acloud_base::Result;
use acloud_base::audit::{Event, Outcome, append};
use acloud_base::secret::unix_now;
use sqlx::{Connection, PgConnection};

const UNBOUND: &str = include_str!("../../sql/live/why_unbound.sql");
const NOTE_DENIAL: &str = include_str!("../../sql/live/note_denial.sql");
const DENIAL_AUDIT_WINDOW_SECONDS: i64 = 3600;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Hop {
    pub provider: String,
    pub provider_digest: String,
    pub provider_blob_hash: String,
    pub provider_export: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(super) enum Unbound {
    Off,
    Refused,
    Missing,
}

pub(super) async fn note_denial(
    c: &mut PgConnection,
    scope: &str,
    generation: i64,
    consumer: &str,
    interface: &str,
) -> Result<()> {
    let mut tx = c.begin().await?;
    let noted: i64 = sqlx::query_scalar(NOTE_DENIAL)
        .bind(scope)
        .bind(consumer)
        .bind(interface)
        .bind(unix_now())
        .bind(DENIAL_AUDIT_WINDOW_SECONDS)
        .fetch_one(&mut *tx)
        .await?;
    if noted > 0 {
        let details = [
            ("scope", scope.to_owned()),
            ("interface", interface.to_owned()),
            ("generation", generation.to_string()),
        ];
        let event = Event::new(None, "component.deny_hop", Outcome::Fail)
            .about("component", consumer, consumer)
            .with(details.map(|(key, value)| (key.to_owned(), value)).into());
        append(&mut tx, &[event]).await?;
    }
    tx.commit().await?;
    Ok(())
}

pub(super) async fn why_unbound(
    c: &mut PgConnection,
    scope: &str,
    generation: i64,
    consumer: &str,
    interface: &str,
) -> Result<Unbound> {
    Ok(sqlx::query_scalar(UNBOUND)
        .bind(scope)
        .bind(generation)
        .bind(consumer)
        .bind(interface)
        .fetch_one(c)
        .await?)
}
