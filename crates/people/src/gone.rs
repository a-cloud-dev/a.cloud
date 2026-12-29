use acloud_base::Result;
use serde_json::json;
use sqlx::PgConnection;

use crate::users::deletion::Fate;

const RECEIVER: &str = "SELECT to_user, to_team FROM people_gone WHERE person = $1";
const NOTE: &str = "SELECT set_config('acloud.fate', $1, true)";
const STANDING: &str = "SELECT NOT coalesce(u.is_team, false) AS is_a_person, u.is_disabled,
        g.person IS NOT NULL AS is_gone
    FROM unnest($1::bigint[]) WITH ORDINALITY AS asked (id, place)
    LEFT JOIN users u USING (id)
    LEFT JOIN people_gone g ON g.person = asked.id
    ORDER BY asked.place";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receiver {
    Person(i64),
    TeamFolder(i64),
    Nobody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Active,
    Away,
    Gone,
    Unknown,
}

pub async fn receiver(conn: &mut PgConnection, person: i64) -> Result<Receiver> {
    let found: Option<(Option<i64>, Option<i64>)> = sqlx::query_as(RECEIVER)
        .bind(person)
        .fetch_optional(conn)
        .await?;
    Ok(match found {
        Some((Some(user), _)) => Receiver::Person(user),
        Some((None, Some(team))) => Receiver::TeamFolder(team),
        _ => Receiver::Nobody,
    })
}

pub async fn standing_of(conn: &mut PgConnection, ids: &[Option<i64>]) -> Result<Vec<Standing>> {
    let found: Vec<(bool, Option<bool>, bool)> =
        sqlx::query_as(STANDING).bind(ids).fetch_all(conn).await?;
    Ok(found
        .into_iter()
        .map(|(is_a_person, is_disabled, is_gone)| match is_disabled {
            Some(false) if is_a_person => Standing::Active,
            Some(true) if is_a_person => Standing::Away,
            None if is_gone => Standing::Gone,
            _ => Standing::Unknown,
        })
        .collect())
}

pub(crate) async fn note_fate(conn: &mut PgConnection, person: i64, fate: Fate) -> Result<()> {
    let (user, team) = match fate {
        Fate::ToUser(user) => (Some(user), None),
        Fate::ToTeamFolder(team) => (None, Some(team)),
        Fate::Keep => (None, None),
    };
    let noted = json!({"person": person, "user": user, "team": team});
    sqlx::query(NOTE)
        .bind(noted.to_string())
        .execute(conn)
        .await?;
    Ok(())
}
