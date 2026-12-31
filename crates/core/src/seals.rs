use acloud_base::audit::{Outcome, record};
use acloud_base::{Result, Tx, set_settings, settings};
use serde_json::Value;

use crate::Cloud;
use crate::iam::By;

pub const SEALED_COLUMNS: [(&str, &str); 8] = [
    ("login_sessions", "id_token_sealed"),
    ("oidc_providers", "client_secret_sealed"),
    ("plugin_keys", "sealed"),
    ("plugin_registries", "token_sealed"),
    ("plugin_secrets", "sealed"),
    ("plugin_sql_logins", "sealed_password"),
    ("plugin_webhooks", "sealed"),
    ("user_security", "totp_secret_sealed"),
];
const SEALED_SETTINGS: [(&str, &str); 2] = [
    ("ai.settings", "sealed_api_key"),
    ("outgoing.server", "password_sealed"),
];
const ONE_AT_A_TIME: &str = "SELECT pg_advisory_xact_lock(hashtextextended('acloud seals', 0))";

pub enum Seal {
    Current,
    Renewed(String),
    Unreadable,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Renewal {
    pub renewed: usize,
    pub unreadable: usize,
}

impl Renewal {
    fn note(&mut self, seal: Seal) -> Option<String> {
        match seal {
            Seal::Current => None,
            Seal::Renewed(fresh) => {
                self.renewed += 1;
                Some(fresh)
            }
            Seal::Unreadable => {
                self.unreadable += 1;
                None
            }
        }
    }
}

impl Cloud {
    pub async fn renew_seals(&self, renew: impl Fn(&str) -> Seal + Send + Sync) -> Result<Renewal> {
        let mut tx = self.base.begin();
        sqlx::query(ONE_AT_A_TIME).execute(tx.conn().await?).await?;
        let mut done = Renewal::default();
        for (table, column) in SEALED_COLUMNS {
            renew_column(&mut tx, (table, column), &renew, &mut done).await?;
        }
        for (key, field) in SEALED_SETTINGS {
            renew_setting(&mut tx, (key, field), &renew, &mut done).await?;
        }
        if done.renewed > 0 {
            let counted = [("renewed", done.renewed), ("unreadable", done.unreadable)];
            let counted = counted
                .map(|(name, count)| (name.to_owned(), count.to_string()))
                .into();
            let event = By::System("seals")
                .event("instance.key.renew", Outcome::Ok)
                .about("instance", "", "")
                .with(counted);
            record(&mut tx, &[event]).await?;
        }
        tx.commit().await?;
        Ok(done)
    }
}

async fn renew_column(
    tx: &mut Tx,
    (table, column): (&str, &str),
    renew: &(impl Fn(&str) -> Seal + Sync),
    done: &mut Renewal,
) -> Result<()> {
    let kept: Vec<(String, String)> = sqlx::query_as(&format!(
        "SELECT ctid::text, {column} FROM {table} WHERE {column} IS NOT NULL FOR UPDATE"
    ))
    .fetch_all(tx.conn().await?)
    .await?;
    let (places, fresh): (Vec<String>, Vec<String>) = kept
        .into_iter()
        .filter_map(|(place, sealed)| Some((place, done.note(renew(&sealed))?)))
        .unzip();
    if places.is_empty() {
        return Ok(());
    }
    sqlx::query(&format!(
        "UPDATE {table} SET {column} = fresh.sealed
         FROM unnest($1::text[], $2::text[]) AS fresh(place, sealed)
         WHERE {table}.ctid = fresh.place::tid"
    ))
    .bind(places)
    .bind(fresh)
    .execute(tx.conn().await?)
    .await?;
    Ok(())
}

async fn renew_setting(
    tx: &mut Tx,
    (key, field): (&str, &str),
    renew: &(impl Fn(&str) -> Seal + Sync),
    done: &mut Renewal,
) -> Result<()> {
    let stored = settings(tx.conn().await?, &[key]).await?.remove(key);
    let Some(Value::Object(mut kept)) = stored.and_then(|text| serde_json::from_str(&text).ok())
    else {
        return Ok(());
    };
    let Some(sealed) = kept.get(field).and_then(Value::as_str) else {
        return Ok(());
    };
    let Some(fresh) = done.note(renew(sealed)) else {
        return Ok(());
    };
    kept.insert(field.to_owned(), Value::String(fresh));
    let text = Value::Object(kept).to_string();
    set_settings(tx, &[(key, Some(&text))]).await
}
