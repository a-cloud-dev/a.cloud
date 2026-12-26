use acloud_base::audit::{self, Event, Outcome};
use acloud_base::{Error, Result, Tx};
use sqlx::PgConnection;

use crate::By;
use crate::users::User;

const MAX_NAME: usize = 64;

const LIST: &str = "SELECT g.id, g.name,
        (SELECT count(*) FROM group_members m WHERE m.group_id = g.id) AS member_count
    FROM groups g
    WHERE ($1::bigint[] IS NULL OR g.id = ANY($1))
      AND ($2::bigint IS NULL OR g.id IN (SELECT group_id FROM group_members WHERE user_id = $2))
    ORDER BY lower(g.name)";

const ADD_MEMBERS: &str = "INSERT INTO group_members (group_id, user_id)
    SELECT g.id, u.id FROM groups g, users u
    WHERE g.id = ANY($1) AND u.id = ANY($2) AND NOT u.is_team
    ON CONFLICT DO NOTHING";

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Group {
    pub id: i64,
    pub name: String,
    pub member_count: i64,
}

#[derive(Clone, Copy, Debug)]
pub enum Which<'a> {
    All,
    Ids(&'a [i64]),
    Of(i64),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GroupChange<'a> {
    pub id: Option<i64>,
    pub name: Option<&'a str>,
    pub members: Option<&'a [i64]>,
}

pub async fn groups(c: &mut PgConnection, which: Which<'_>) -> Result<Vec<Group>> {
    let (ids, person) = match which {
        Which::All => (None, None),
        Which::Ids(ids) => (Some(ids), None),
        Which::Of(person) => (None, Some(person)),
    };
    Ok(sqlx::query_as(LIST)
        .bind(ids)
        .bind(person)
        .fetch_all(c)
        .await?)
}

pub async fn save_groups(
    tx: &mut Tx,
    by: &By<'_>,
    changes: &[GroupChange<'_>],
) -> Result<Vec<Group>> {
    by.administering_first(tx.conn().await?).await?;
    let mut ids = Vec::with_capacity(changes.len());
    let mut events = Vec::new();
    for change in changes {
        let (id, name, added) = saved(tx.conn().await?, change).await?;
        if added {
            events.push(event(by, "admin.group.create", id, &name));
        }
        if let Some(members) = change.members {
            replace_members(tx.conn().await?, id, members).await?;
            events.push(event(by, "admin.group.members", id, &name));
        }
        ids.push(id);
    }
    audit::record(tx, &events).await?;
    groups(tx.conn().await?, Which::Ids(&ids)).await
}

async fn saved(c: &mut PgConnection, change: &GroupChange<'_>) -> Result<(i64, String, bool)> {
    let name = change.name.map(valid_name).transpose()?;
    let Some(id) = change.id else {
        let name = name.ok_or_else(|| Error::invalid("name", "a new group needs a name"))?;
        let id = sqlx::query_scalar("INSERT INTO groups (name) VALUES ($1) RETURNING id")
            .bind(name)
            .fetch_one(c)
            .await
            .map_err(|error| Error::from(error).or_exists(name))?;
        return Ok((id, name.to_owned(), true));
    };
    let held: String = sqlx::query_scalar("SELECT name FROM groups WHERE id = $1 FOR UPDATE")
        .bind(id)
        .fetch_one(&mut *c)
        .await?;
    if let Some(name) = name.filter(|name| *name != held.as_str()) {
        sqlx::query("UPDATE groups SET name = $2 WHERE id = $1")
            .bind(id)
            .bind(name)
            .execute(c)
            .await
            .map_err(|error| Error::from(error).or_exists(name))?;
    }
    Ok((id, held, false))
}

fn valid_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() || name.len() > MAX_NAME {
        return Err(Error::invalid("name", "use 1 to 64 characters"));
    }
    Ok(name)
}

async fn replace_members(c: &mut PgConnection, id: i64, members: &[i64]) -> Result<()> {
    sqlx::query("DELETE FROM group_members WHERE group_id = $1 AND NOT (user_id = ANY($2))")
        .bind(id)
        .bind(members)
        .execute(&mut *c)
        .await?;
    sqlx::query(ADD_MEMBERS)
        .bind(&[id][..])
        .bind(members)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn delete_groups(tx: &mut Tx, by: &By<'_>, ids: &[i64]) -> Result<()> {
    by.administering_first(tx.conn().await?).await?;
    let deleted: Vec<(i64, String)> =
        sqlx::query_as("DELETE FROM groups WHERE id = ANY($1) RETURNING id, name")
            .bind(ids)
            .fetch_all(tx.conn().await?)
            .await?;
    if deleted.len() < ids.len() {
        return Err(Error::NotFound);
    }
    let events: Vec<Event> = deleted
        .into_iter()
        .map(|(id, name)| event(by, "admin.group.delete", id, &name))
        .collect();
    audit::record(tx, &events).await
}

pub async fn set_memberships(
    tx: &mut Tx,
    by: &By<'_>,
    person: i64,
    group_ids: &[i64],
) -> Result<()> {
    by.administering_first(tx.conn().await?).await?;
    let username: String =
        sqlx::query_scalar("SELECT username FROM users WHERE id = $1 AND NOT is_team FOR UPDATE")
            .bind(person)
            .fetch_one(tx.conn().await?)
            .await?;
    sqlx::query("DELETE FROM group_members WHERE user_id = $1 AND NOT (group_id = ANY($2))")
        .bind(person)
        .bind(group_ids)
        .execute(tx.conn().await?)
        .await?;
    join(tx.conn().await?, person, group_ids).await?;
    let changed =
        by.event("admin.user.groups", Outcome::Ok)
            .about("user", &person.to_string(), &username);
    audit::record(tx, &[changed]).await
}

pub(crate) async fn join(c: &mut PgConnection, person: i64, group_ids: &[i64]) -> Result<()> {
    sqlx::query(ADD_MEMBERS)
        .bind(group_ids)
        .bind(&[person][..])
        .execute(c)
        .await?;
    Ok(())
}

fn event(by: &By<'_>, action: &str, group: i64, name: &str) -> Event {
    by.event(action, Outcome::Ok)
        .about("group", &group.to_string(), name)
}

pub async fn members(c: &mut PgConnection, id: i64) -> Result<Vec<User>> {
    Ok(sqlx::query_as(
        "SELECT u.* FROM users u JOIN group_members m ON m.user_id = u.id
         WHERE m.group_id = $1 ORDER BY lower(u.display_name)",
    )
    .bind(id)
    .fetch_all(c)
    .await?)
}
