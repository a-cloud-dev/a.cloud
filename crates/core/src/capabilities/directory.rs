use super::{Capabilities, CapabilityError, CapabilityResult, Invocation};

const MAX_FOUND: u32 = 50;
const MAX_LOOKUP: usize = 200;
const MAX_TEXT: usize = 100;

const FIND: &str = "SELECT is_group, id, name FROM (
    SELECT false AS is_group, id, display_name AS name FROM users
    WHERE NOT is_disabled AND NOT is_team
      AND (lower(display_name) LIKE $1 ESCAPE '\\' OR lower(username) LIKE $1 ESCAPE '\\')
    UNION ALL
    SELECT true, id, name FROM groups WHERE lower(name) LIKE $1 ESCAPE '\\') found
    ORDER BY lower(name), is_group, id LIMIT $2";
const LOOKUP: &str = "SELECT false AS is_group, id, display_name AS name FROM users
    WHERE id = ANY($1) AND NOT is_disabled AND NOT is_team
    UNION ALL
    SELECT true, id, name FROM groups WHERE id = ANY($2)
    ORDER BY 1, 2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Party {
    pub is_group: bool,
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyRef {
    pub is_group: bool,
    pub id: String,
}

fn party((is_group, id, name): (bool, i64, String)) -> Party {
    Party {
        is_group,
        id: id.to_string(),
        name,
    }
}

fn pattern(text: &str) -> String {
    let escaped = text
        .trim()
        .to_lowercase()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

impl Capabilities {
    pub async fn find_parties(
        &self,
        invocation: &Invocation,
        text: &str,
        limit: u32,
    ) -> CapabilityResult<Vec<Party>> {
        self.require_user(invocation).await?;
        if text.len() > MAX_TEXT {
            return Err(CapabilityError::Limit("the text is too long".into()));
        }
        let found: Vec<(bool, i64, String)> = sqlx::query_as(FIND)
            .bind(pattern(text))
            .bind(i64::from(limit.min(MAX_FOUND)))
            .fetch_all(&self.db)
            .await?;
        Ok(found.into_iter().map(party).collect())
    }

    pub async fn lookup_parties(
        &self,
        invocation: &Invocation,
        wanted: &[PartyRef],
    ) -> CapabilityResult<Vec<Party>> {
        self.require_user(invocation).await?;
        if wanted.len() > MAX_LOOKUP {
            return Err(CapabilityError::Limit(format!(
                "at most {MAX_LOOKUP} people and groups in one lookup"
            )));
        }
        let of = |is_group: bool| -> Vec<i64> {
            wanted
                .iter()
                .filter(|one| one.is_group == is_group)
                .filter_map(|one| one.id.parse().ok())
                .collect()
        };
        let found: Vec<(bool, i64, String)> = sqlx::query_as(LOOKUP)
            .bind(of(false))
            .bind(of(true))
            .fetch_all(&self.db)
            .await?;
        Ok(found.into_iter().map(party).collect())
    }
}
