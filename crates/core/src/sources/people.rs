use std::collections::HashSet;

use acloud_base::{Ctx, Result};
use acloud_search::{Hit, Kind, Place, Source, Target, locate};
use async_trait::async_trait;
use sqlx::PgConnection;

const NAMED: &str = "SELECT u.id, u.display_name, u.username FROM users u
    WHERE NOT u.is_disabled AND NOT u.is_team
      AND lower(u.username || ' ' || u.display_name || ' '
                || CASE WHEN u.email_confirmed THEN u.email ELSE '' END)
          LIKE '%' || $1 || '%' ESCAPE '\\'
    ORDER BY (lower(u.display_name) LIKE $1 || '%' ESCAPE '\\') DESC, lower(u.display_name)
    LIMIT 20";
const VISIBLE: &str =
    "SELECT u.id FROM users u WHERE u.id = ANY($1) AND NOT u.is_disabled AND NOT u.is_team";

pub(super) struct PeopleSource;

fn escaped(words: &str) -> String {
    let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    words
        .join(" ")
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn hit((id, name, username): (i64, String, String)) -> Hit {
    Hit {
        kind: Kind::Person,
        id,
        title: name,
        path: username,
        snippet: None,
        author_id: None,
        author_name: None,
        modified_at: 0,
        score: 0.0,
        target: Target::None,
    }
}

#[async_trait]
impl Source for PeopleSource {
    fn kind(&self) -> Kind {
        Kind::Person
    }

    async fn places(&self, _: &mut PgConnection, ctx: &Ctx<'_>) -> Result<Vec<i64>> {
        let me = ctx.require_person()?;
        Ok(vec![locate(Place::Person, me), locate(Place::Org, 0)])
    }

    async fn visible(
        &self,
        c: &mut PgConnection,
        ctx: &Ctx<'_>,
        ids: &[i64],
    ) -> Result<HashSet<i64>> {
        ctx.require_person()?;
        let visible = sqlx::query_scalar(VISIBLE).bind(ids).fetch_all(c).await?;
        Ok(visible.into_iter().collect())
    }

    async fn named(&self, c: &mut PgConnection, ctx: &Ctx<'_>, words: &str) -> Result<Vec<Hit>> {
        ctx.require_person()?;
        let words = escaped(words);
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let found: Vec<(i64, String, String)> =
            sqlx::query_as(NAMED).bind(words).fetch_all(c).await?;
        Ok(found.into_iter().map(hit).collect())
    }
}
