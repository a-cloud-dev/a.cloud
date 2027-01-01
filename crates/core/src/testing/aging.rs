use sqlx::{Connection, PgConnection, PgPool, Postgres, Transaction};

use crate::Result;

pub async fn expire_share(db: &PgPool, share_id: i64) -> Result<()> {
    sqlx::query("UPDATE shares SET expires_at = 1 WHERE id = $1")
        .bind(share_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn age_confirmations(db: &PgPool, seconds: i64) -> Result<()> {
    sqlx::query("UPDATE assistant_confirmations SET created_at = created_at - $1")
        .bind(seconds)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn kept_confirmations(db: &PgPool) -> Result<i64> {
    Ok(
        sqlx::query_scalar("SELECT count(*) FROM assistant_confirmations")
            .fetch_one(db)
            .await?,
    )
}

pub async fn steady_for(db: &PgPool, server: &str, seconds: i64) -> Result<()> {
    sqlx::query("UPDATE cloud_servers SET steady_since = steady_since - $2 WHERE name = $1")
        .bind(server)
        .bind(seconds)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn a_server_gone_for(db: &PgPool, server: &str, seconds: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO cloud_servers (name, version, store, connections, seen_at, steady_since)
         VALUES ($1, '0.8.5', 's3:all/', 1, extract(epoch FROM now()) - $2, 0)",
    )
    .bind(server)
    .bind(seconds)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn age_installations(db: &PgPool, seconds: i64) -> Result<()> {
    sqlx::query("UPDATE app_installations SET changed_at = changed_at - $1")
        .bind(seconds)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn hide_installations(db: &PgPool, is_hidden: bool) -> Result<()> {
    let statement = if is_hidden {
        "ALTER TABLE app_installations RENAME TO app_installations_away"
    } else {
        "ALTER TABLE app_installations_away RENAME TO app_installations"
    };
    sqlx::query(statement).execute(db).await?;
    Ok(())
}

pub async fn age_servers(db: &PgPool, seconds: i64) -> Result<()> {
    sqlx::query(
        "UPDATE cloud_servers SET seen_at = seen_at - $1, steady_since = steady_since - $1",
    )
    .bind(seconds)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn age_signs(db: &PgPool, seconds: i64) -> Result<()> {
    for statement in [
        "UPDATE pool_signs SET seen_at = seen_at - $1",
        "UPDATE part_signs SET seen_at = seen_at - $1",
    ] {
        sqlx::query(statement).bind(seconds).execute(db).await?;
    }
    Ok(())
}

pub async fn age_work(db: &PgPool, seconds: i64) -> Result<()> {
    sqlx::query("UPDATE plugin_work SET run_at = run_at - $1 * 1000000")
        .bind(seconds)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn age_page_files(db: &PgPool, seconds: i64) -> Result<()> {
    sqlx::query("UPDATE page_files SET seen_at = seen_at - $1")
        .bind(seconds)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn queue_message(db: &PgPool, user_id: i64, recipients: &[&str]) -> Result<i64> {
    sqlx::query(
        "INSERT INTO plugins (id, version, runtime, manifest_json, installed_at, updated_at)
         VALUES ('testing', '1.0.0', 'component', '{}', 0, 0) ON CONFLICT (id) DO NOTHING",
    )
    .execute(db)
    .await?;
    Ok(sqlx::query_scalar(
        "INSERT INTO outgoing_messages (user_id, plugin_id, key, subject, recipients, statuses,
            details, content, send_at, created_at)
         VALUES ($1, 'testing', md5(random()::text), 'Lunch', $2,
            array_fill('pending'::text, ARRAY[cardinality($2)]),
            array_fill(''::text, ARRAY[cardinality($2)]), $3, 1, 1) RETURNING id",
    )
    .bind(user_id)
    .bind(recipients)
    .bind(b"Subject: Lunch\n\nAt noon.\n.\n".as_slice())
    .fetch_one(db)
    .await?)
}

pub async fn message_statuses(db: &PgPool, id: i64) -> Result<(String, Vec<String>, Vec<String>)> {
    Ok(
        sqlx::query_as("SELECT state, statuses, details FROM outgoing_messages WHERE id = $1")
            .bind(id)
            .fetch_one(db)
            .await?,
    )
}

pub async fn set_deleted_at(db: &PgPool, user_id: i64, at: i64) -> Result<()> {
    sqlx::query("UPDATE users SET deleted_at = $2 WHERE id = $1")
        .bind(user_id)
        .bind(at)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn cache_extract(db: &PgPool, blob: &str, extracted_at: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO search_extract_cache (blob, body, extracted_at) VALUES ($1, 'text', $2)",
    )
    .bind(blob)
    .bind(extracted_at)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn leftovers(db: &PgPool) -> Result<[i64; 2]> {
    let (shares, extracts) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM shares), (SELECT count(*) FROM search_extract_cache)",
    )
    .fetch_one(db)
    .await?;
    Ok([shares, extracts])
}

pub async fn refuse_deleting(db: &PgPool, table: &str, id: i64) -> Result<()> {
    sqlx::query(
        "CREATE OR REPLACE FUNCTION refuse_delete() RETURNS TRIGGER LANGUAGE plpgsql AS \
         $$ BEGIN IF old.id = TG_ARGV[0]::bigint THEN RAISE EXCEPTION 'refused'; END IF; \
         RETURN old; END $$",
    )
    .execute(db)
    .await?;
    sqlx::query(&format!(
        "CREATE TRIGGER refuse_delete_{table} BEFORE DELETE ON {table} \
         FOR EACH ROW EXECUTE FUNCTION refuse_delete('{id}')"
    ))
    .execute(db)
    .await?;
    Ok(())
}

pub async fn lock_count(db: &PgPool) -> Result<i64> {
    Ok(sqlx::query_scalar("SELECT count(*) FROM node_locks")
        .fetch_one(db)
        .await?)
}

pub async fn forget_newest_migration(database_url: &str) -> Result<i64> {
    let mut database = PgConnection::connect(database_url).await?;
    let version = sqlx::query_scalar(
        "DELETE FROM _sqlx_migrations
         WHERE version = (SELECT max(version) FROM _sqlx_migrations) RETURNING version",
    )
    .fetch_one(&mut database)
    .await?;
    database.close().await?;
    Ok(version)
}

pub async fn newest_migration(database_url: &str) -> Result<Option<i64>> {
    let mut database = PgConnection::connect(database_url).await?;
    let version = sqlx::query_scalar("SELECT max(version) FROM _sqlx_migrations")
        .fetch_one(&mut database)
        .await?;
    database.close().await?;
    Ok(version)
}

pub async fn age_dead_blobs(db: &PgPool) -> Result<()> {
    sqlx::query("UPDATE dead_blobs SET dead_since = 0")
        .execute(db)
        .await?;
    Ok(())
}

pub async fn expire_sign_in_steps(db: &PgPool) -> Result<()> {
    sqlx::query("UPDATE sign_in_steps SET expires_at = 1")
        .execute(db)
        .await?;
    Ok(())
}

pub async fn age_loose_pieces(db: &PgPool) -> Result<()> {
    sqlx::query("UPDATE loose_pieces SET since = 0")
        .execute(db)
        .await?;
    Ok(())
}

pub async fn loose_pieces(db: &PgPool) -> Result<Vec<String>> {
    let pieces = sqlx::query_scalar("SELECT piece FROM loose_pieces");
    Ok(pieces.fetch_all(db).await?)
}

pub async fn age_upload(db: &PgPool, person: i64, name: &str) -> Result<()> {
    sqlx::query("UPDATE open_uploads SET changed_at = 0 WHERE person = $1 AND name = $2")
        .bind(person)
        .bind(name)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn age_app_sources(db: &PgPool, only_due: &str, seconds: i64) -> Result<()> {
    sqlx::query(
        "UPDATE plugin_registries SET synced_at = floor(extract(epoch FROM now()))::bigint
             - CASE WHEN id = $1 THEN $2 ELSE 0 END",
    )
    .bind(only_due)
    .bind(seconds)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn hold_recovery_codes(
    db: &PgPool,
    user_id: i64,
) -> Result<Transaction<'static, Postgres>> {
    let mut held = db.begin().await?;
    sqlx::query("SELECT 1 FROM recovery_codes WHERE user_id = $1 FOR UPDATE")
        .bind(user_id)
        .execute(&mut *held)
        .await?;
    Ok(held)
}

pub async fn somebody_waits_for_a_row(db: &PgPool) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_stat_activity
         WHERE datname = current_database() AND wait_event_type = 'Lock')",
    )
    .fetch_one(db)
    .await?)
}

pub async fn age_attempts(db: &PgPool, seconds: i64, keys_like: &[&str]) -> Result<()> {
    sqlx::query("UPDATE login_attempts SET started = started - $1 WHERE key LIKE ANY($2)")
        .bind(seconds)
        .bind(keys_like)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn age_known_places(db: &PgPool, seconds: i64) -> Result<()> {
    sqlx::query("UPDATE account_places SET seen_at = seen_at - $1")
        .bind(seconds)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn known_places(db: &PgPool) -> Result<i64> {
    Ok(sqlx::query_scalar("SELECT count(*) FROM account_places")
        .fetch_one(db)
        .await?)
}

pub async fn age_versions(db: &PgPool) -> Result<()> {
    age_versions_by(db, acloud_apps::EARLIER_EDITION_SECONDS + 2).await
}

pub async fn age_versions_by(db: &PgPool, seconds: i64) -> Result<()> {
    sqlx::query("UPDATE plugin_component_versions SET used_at = used_at - $1")
        .bind(seconds)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn lose_versions(owner: &PgPool) -> Result<()> {
    sqlx::query("ALTER TABLE plugin_component_versions RENAME TO lost_versions")
        .execute(owner)
        .await?;
    Ok(())
}

pub async fn age_earlier_editions(db: &PgPool, seconds: i64) -> Result<()> {
    sqlx::query("UPDATE plugin_component_earlier_editions SET replaced_at = replaced_at - $1")
        .bind(seconds)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn close_every_source(db: &PgPool) -> Result<()> {
    sqlx::query("UPDATE plugin_registries SET enabled = false")
        .execute(db)
        .await?;
    Ok(())
}
