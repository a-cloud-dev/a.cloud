use std::collections::BTreeSet;

use acloud_base::secret::unix_now;
use acloud_base::{Error, Result, Tx};
use acloud_people::{Administrator, By};
use serde_json::Value;
use sqlx::PgConnection;

use super::{
    AuthorAnswer, AuthorQuestion, KeyChange, Keys, News, followed, move_along, named_next,
    question, record, tell,
};
use crate::door::overrule;
use crate::error::ComponentError;
use crate::installed::shown_name_in;

pub(crate) async fn take_over(
    tx: &mut Tx,
    registry: &str,
    listed: &[KeyChange],
    by: Administrator<'_>,
) -> std::result::Result<(), ComponentError> {
    let c = tx.conn().await?;
    store(c, registry, listed).await?;
    let signed: BTreeSet<&str> = listed
        .iter()
        .filter(|one| one.is_signed)
        .map(|one| one.app.as_str())
        .collect();
    let installed: Vec<(String, Value)> = sqlx::query_as(
        "SELECT id, manifest_json FROM plugins
         WHERE source_registry_id = $1 AND id = ANY ($2) ORDER BY id",
    )
    .bind(registry)
    .bind(Vec::from_iter(signed))
    .fetch_all(&mut *c)
    .await?;
    for (app, manifest) in installed {
        let name = shown_name_in(&manifest, "en").unwrap_or(&app);
        follow(c, (&app, name), (registry, listed), by).await?;
    }
    ask(c, registry, by).await
}

async fn store(c: &mut PgConnection, registry: &str, listed: &[KeyChange]) -> Result<()> {
    sqlx::query("DELETE FROM plugin_author_replacements WHERE registry_id = $1")
        .bind(registry)
        .execute(&mut *c)
        .await?;
    for one in listed.iter().filter(|one| !one.is_signed) {
        sqlx::query(
            "INSERT INTO plugin_author_replacements (registry_id, plugin_id, from_key, to_key)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (registry_id, plugin_id, from_key) DO UPDATE SET to_key = excluded.to_key",
        )
        .bind(registry)
        .bind(&one.app)
        .bind(&one.from)
        .bind(&one.to)
        .execute(&mut *c)
        .await?;
    }
    Ok(())
}

async fn follow(
    c: &mut PgConnection,
    (app, name): (&str, &str),
    (registry, listed): (&str, &[KeyChange]),
    by: Administrator<'_>,
) -> std::result::Result<(), ComponentError> {
    let keys = Keys::load(c, app).await?;
    let Some(current) = keys.current.as_deref() else {
        return Ok(());
    };
    let path = followed(app, (current, &keys.known), listed);
    if !path.is_empty() {
        move_along(c, app, &path).await?;
        let what = ("admin.app.author_change", app, name);
        record(c, what, Some(current), &path, by).await?;
        tell(c, (app, name), News::Changed).await?;
    }
    let seen = keys.known.iter().map(String::as_str);
    let seen: BTreeSet<&str> = seen.chain(path.iter().copied()).collect();
    let current = path.last().copied().unwrap_or(current);
    let next = Vec::from_iter(named_next(app, current, &seen, listed));
    if next.len() > 1 && dispute(c, app).await? {
        let what = ("admin.app.author_disputed", app, name);
        record(c, what, Some(current), &next, by).await?;
        let registry: String =
            sqlx::query_scalar("SELECT name FROM plugin_registries WHERE id = $1")
                .bind(registry)
                .fetch_one(&mut *c)
                .await?;
        tell(c, (app, name), News::Disputed(&registry)).await?;
    }
    Ok(())
}

async fn dispute(c: &mut PgConnection, app: &str) -> Result<bool> {
    let marked = sqlx::query(
        "UPDATE plugin_author_keys SET is_disputed = true
         WHERE plugin_id = $1 AND left_at IS NULL AND NOT is_disputed",
    )
    .bind(app)
    .execute(c)
    .await?;
    Ok(marked.rows_affected() == 1)
}

async fn ask(
    c: &mut PgConnection,
    registry: &str,
    by: Administrator<'_>,
) -> std::result::Result<(), ComponentError> {
    let open: Vec<AuthorQuestion> = sqlx::query_as(
        "WITH asked AS (
             INSERT INTO plugin_author_answers (plugin_id, from_key, to_key, asked_at)
             SELECT plugin_id, from_key, to_key, $2 FROM plugin_author_questions
             WHERE registry_id = $1 AND is_installed
             ON CONFLICT (plugin_id, from_key, to_key) DO NOTHING
             RETURNING plugin_id)
         SELECT q.* FROM plugin_author_questions q JOIN asked USING (plugin_id)
         ORDER BY q.plugin_id",
    )
    .bind(registry)
    .bind(unix_now())
    .fetch_all(&mut *c)
    .await?;
    for one in open {
        let (app, name) = (one.plugin_id.as_str(), one.name.as_str());
        let what = ("admin.app.author_question", app, name);
        record(c, what, Some(&one.from_key), &[&one.to_key], by).await?;
        tell(c, (app, name), News::Asked(&one.registry)).await?;
    }
    Ok(())
}

pub async fn answer_author(
    tx: &mut Tx,
    answer: AuthorAnswer<'_>,
    by: &By<'_>,
) -> std::result::Result<(), ComponentError> {
    let By::Person(..) = by else {
        return Err(Error::Forbidden.into());
    };
    let c = tx.conn().await?;
    let operator = overrule(c, by).await?.by;
    let asked = question(c, answer.app).await?;
    let answered = (answer.old_key, answer.new_key);
    let asked = asked.filter(|one| (one.from_key.as_str(), one.to_key.as_str()) == answered);
    let asked = asked.ok_or_else(|| Error::invalid("author", "the question has changed"))?;
    sqlx::query(
        "INSERT INTO plugin_author_answers
             (plugin_id, from_key, to_key, asked_at, is_accepted, answered_by)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (plugin_id, from_key, to_key) DO UPDATE
             SET is_accepted = excluded.is_accepted, answered_by = excluded.answered_by",
    )
    .bind(answer.app)
    .bind(&asked.from_key)
    .bind(&asked.to_key)
    .bind(unix_now())
    .bind(answer.accepts)
    .bind(operator.id())
    .execute(&mut *c)
    .await?;
    let action = if answer.accepts {
        move_along(c, answer.app, &[&asked.to_key]).await?;
        "admin.app.author_accept"
    } else {
        "admin.app.author_decline"
    };
    let what = (action, answer.app, asked.name.as_str());
    record(c, what, Some(&asked.from_key), &[&asked.to_key], operator).await
}
