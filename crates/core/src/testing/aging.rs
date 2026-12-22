use sqlx::PgPool;

use crate::Result;

pub async fn expire_share(db: &PgPool, share_id: i64) -> Result<()> {
    sqlx::query("UPDATE shares SET expires_at = 1 WHERE id = $1")
        .bind(share_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn set_mail_finished_at(db: &PgPool, queue_id: i64, at: i64) -> Result<()> {
    sqlx::query("UPDATE mail_queue SET finished_at = $2, dsn_needed = FALSE WHERE id = $1")
        .bind(queue_id)
        .bind(at)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn set_deleted_at(db: &PgPool, user_id: i64, at: i64) -> Result<()> {
    sqlx::query("UPDATE users SET deleted_at = $2 WHERE id = $1")
        .bind(user_id)
        .bind(at)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn unlink_mail(db: &PgPool, user_id: i64) -> Result<()> {
    sqlx::query(
        "DELETE FROM mail_mailbox_messages x USING mail_messages m \
         WHERE m.id = x.message_id AND m.user_id = $1",
    )
    .bind(user_id)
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

pub async fn folded_edit(db: &PgPool, file_id: i64, created_at: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO editing_docs (file_id, head, base_seq, base_etag, updated_at) \
         VALUES ($1, 1, 1, 'etag', $2) ON CONFLICT (file_id) DO NOTHING",
    )
    .bind(file_id)
    .bind(created_at)
    .execute(db)
    .await?;
    sqlx::query(
        "INSERT INTO editing_ops (file_id, epoch, seq, user_id, connection, client_op_id, \
           base_seq, command, params, bytes, created_at) \
         VALUES ($1, 1, 1, 0, 'c', 'op', 0, 'insert', '{}', 2, $2)",
    )
    .bind(file_id)
    .bind(created_at)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn leftovers(db: &PgPool) -> Result<[i64; 6]> {
    let (shares, queue, messages, threads, extracts, edits) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM shares), (SELECT count(*) FROM mail_queue), \
           (SELECT count(*) FROM mail_messages), (SELECT count(*) FROM mail_threads), \
           (SELECT count(*) FROM search_extract_cache), (SELECT count(*) FROM editing_ops)",
    )
    .fetch_one(db)
    .await?;
    Ok([shares, queue, messages, threads, extracts, edits])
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
