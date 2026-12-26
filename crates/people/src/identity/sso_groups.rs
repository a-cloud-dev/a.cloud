use std::collections::BTreeSet;

use sqlx::PgPool;

use acloud_base::Result;

const MAX_GROUP_NAME: usize = 64;

pub(super) async fn sync(
    db: &PgPool,
    user_id: i64,
    names: &[String],
    remove_stale: bool,
) -> Result<()> {
    let wanted = clean(names);
    let mut tx = db.begin().await?;
    let mut wanted_ids = Vec::new();
    for name in &wanted {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO groups (name) VALUES ($1)
             ON CONFLICT (lower(name)) DO UPDATE SET name = groups.name RETURNING id",
        )
        .bind(name)
        .fetch_one(&mut *tx)
        .await?;
        wanted_ids.push(id);
    }
    sqlx::query(
        "DELETE FROM sso_memberships s WHERE s.user_id = $1
         AND NOT EXISTS (SELECT FROM group_members m WHERE m.user_id = s.user_id AND m.group_id = s.group_id)",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    let added: Vec<i64> = sqlx::query_scalar(
        "INSERT INTO group_members (group_id, user_id)
         SELECT g, $1 FROM unnest($2::bigint[]) AS g ON CONFLICT DO NOTHING RETURNING group_id",
    )
    .bind(user_id)
    .bind(&wanted_ids)
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO sso_memberships (user_id, group_id)
         SELECT $1, g FROM unnest($2::bigint[]) AS g ON CONFLICT DO NOTHING",
    )
    .bind(user_id)
    .bind(&added)
    .execute(&mut *tx)
    .await?;
    if remove_stale {
        drop_stale(&mut tx, user_id, &wanted_ids).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn drop_stale(tx: &mut sqlx::PgConnection, user_id: i64, wanted_ids: &[i64]) -> Result<()> {
    let stale: Vec<i64> = sqlx::query_scalar(
        "DELETE FROM sso_memberships WHERE user_id = $1 AND NOT (group_id = ANY($2)) RETURNING group_id",
    )
    .bind(user_id)
    .bind(wanted_ids)
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM group_members WHERE user_id = $1 AND group_id = ANY($2)")
        .bind(user_id)
        .bind(&stale)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

fn clean(names: &[String]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut cleaned = Vec::new();
    for name in names {
        let name = name.trim().trim_start_matches('/').trim();
        if name.is_empty() || name.chars().count() > MAX_GROUP_NAME {
            continue;
        }
        if seen.insert(name.to_lowercase()) {
            cleaned.push(name.to_owned());
        }
    }
    cleaned
}
