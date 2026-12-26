use sqlx::PgConnection;

use crate::{Error, Result};

const CONSENT: &str = "ACLOUD_DELETE_OLD_APP_DATA";
const MADE_BY_PEOPLE: [(&str, &str); 7] = [
    ("dav_objects", "calendars and contacts"),
    ("calendar_subscriptions", "calendars and contacts"),
    ("mail_domains", "mail"),
    ("mail_messages", "mail"),
    ("mail_queue", "mail"),
    ("chat_events", "chat"),
    ("chat_media", "chat"),
];

pub(crate) async fn refuse_to_delete_unasked(database: &mut PgConnection) -> Result<()> {
    if std::env::var(CONSENT).is_ok_and(|answer| answer == "yes") {
        return Ok(());
    }
    let mut lost: Vec<&str> = Vec::new();
    for (table, name) in MADE_BY_PEOPLE {
        if !lost.contains(&name) && holds_rows(database, table).await? {
            lost.push(name);
        }
    }
    if lost.is_empty() {
        return Ok(());
    }
    Err(Error::invalid(
        "update",
        format!(
            "this version deletes all {} for good: make a backup with the version you had, \
             then set {CONSENT}=yes",
            lost.join(", ")
        ),
    ))
}

async fn holds_rows(database: &mut PgConnection, table: &str) -> Result<bool> {
    let exists: bool = sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
        .bind(table)
        .fetch_one(&mut *database)
        .await?;
    Ok(exists
        && sqlx::query_scalar(&format!("SELECT EXISTS (SELECT FROM {table})"))
            .fetch_one(database)
            .await?)
}
