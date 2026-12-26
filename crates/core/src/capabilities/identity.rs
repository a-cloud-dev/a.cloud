use sqlx::PgConnection;

use super::{CapabilityError, CapabilityResult, Invocation, Principal};

pub const MAX_LOOKUP: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorKind {
    User,
    Service,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    pub id: String,
    pub account: Option<String>,
    pub display_name: String,
    pub language: Option<String>,
    pub time_zone: Option<String>,
    pub kind: ActorKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub display_name: String,
}

pub(super) async fn require_user(c: &mut PgConnection, by: &Invocation) -> CapabilityResult<i64> {
    let Principal::User(user) = by.principal else {
        return Err(CapabilityError::Denied);
    };
    let enabled: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND NOT is_disabled)")
            .bind(user)
            .fetch_one(c)
            .await?;
    if enabled {
        Ok(user)
    } else {
        Err(CapabilityError::Denied)
    }
}

pub(super) async fn asking(c: &mut PgConnection, by: &Invocation) -> CapabilityResult<Option<i64>> {
    match &by.principal {
        Principal::Service(plugin) if *plugin == by.plugin => Ok(None),
        _ => require_user(c, by).await.map(Some),
    }
}

pub async fn actor(c: &mut PgConnection, by: &Invocation) -> CapabilityResult<Actor> {
    match &by.principal {
        Principal::Service(name) => Ok(Actor {
            id: name.clone(),
            account: None,
            display_name: name.clone(),
            language: None,
            time_zone: None,
            kind: ActorKind::Service,
        }),
        Principal::User(user) => {
            let found: Option<(String, String, String, String)> = sqlx::query_as(
                "SELECT username, display_name, time_zone, language FROM users
                 WHERE id = $1 AND NOT is_disabled",
            )
            .bind(user)
            .fetch_optional(c)
            .await?;
            let (account, display_name, time_zone, language) =
                found.ok_or(CapabilityError::Denied)?;
            Ok(Actor {
                id: user.to_string(),
                account: Some(account),
                display_name,
                language: Some(language).filter(|code| !code.is_empty()),
                time_zone: Some(time_zone).filter(|zone| !zone.is_empty()),
                kind: ActorKind::User,
            })
        }
    }
}

pub async fn people(
    c: &mut PgConnection,
    by: &Invocation,
    ids: &[String],
) -> CapabilityResult<Vec<Person>> {
    require_user(c, by).await?;
    if ids.len() > MAX_LOOKUP {
        return Err(CapabilityError::Limit(format!(
            "at most {MAX_LOOKUP} people in one lookup"
        )));
    }
    let wanted: Vec<i64> = ids.iter().filter_map(|id| id.parse().ok()).collect();
    let found: Vec<(i64, String)> = sqlx::query_as(
        "SELECT id, display_name FROM users
         WHERE id = ANY($1) AND NOT is_disabled ORDER BY id",
    )
    .bind(wanted)
    .fetch_all(c)
    .await?;
    Ok(found
        .into_iter()
        .map(|(id, display_name)| Person {
            id: id.to_string(),
            display_name,
        })
        .collect())
}
