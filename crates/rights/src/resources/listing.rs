use std::collections::HashSet;

use sqlx::PgConnection;

use super::declared::declared_on;
use super::{About, Resources, check_reference, unavailable};
use crate::lens::{Granted, PluginLens, Reach};
use crate::{Call, Error, Result};

pub const MAX_PAGE: usize = 1000;

const ACCESSIBLE: &str = "WITH mine AS (
    SELECT resource_id FROM plugin_resources
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND owner_id = $4 AND resource_id > $5
    UNION
    SELECT resource_id FROM plugin_resource_shares
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id > $5 AND $6 = ANY(actions)
      AND (everyone OR user_id = $4 OR group_id IN (SELECT group_id FROM group_members WHERE user_id = $4)))
SELECT r.resource_id, r.number, coalesce(r.owner_id = $4, false) AS is_owner,
    ARRAY(SELECT DISTINCT unnest(s.actions) FROM plugin_resource_shares s
          WHERE s.tenant = r.tenant AND s.plugin_id = r.plugin_id AND s.kind = r.kind
            AND s.resource_id = r.resource_id
            AND (s.everyone OR s.user_id = $4
                 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $4))
    ) AS actions
FROM mine JOIN plugin_resources r ON r.tenant = $1 AND r.plugin_id = $2 AND r.kind = $3
    AND r.resource_id = mine.resource_id
WHERE r.number <> ALL($7)
    AND (coalesce(r.owner_id = $4, false) OR EXISTS (SELECT 1 FROM plugin_resource_shares s
        WHERE s.tenant = r.tenant AND s.plugin_id = r.plugin_id AND s.kind = r.kind
            AND s.resource_id = r.resource_id AND $9 = ANY(s.actions)
            AND (s.everyone OR s.user_id = $4
                 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $4))))
ORDER BY r.resource_id LIMIT $8";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accessible {
    pub id: String,
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccessiblePage {
    pub resources: Vec<Accessible>,
    pub next: Option<String>,
}

#[derive(sqlx::FromRow)]
struct Row {
    resource_id: String,
    #[sqlx(flatten)]
    granted: Granted,
}

impl Row {
    fn accessible(self, reaches: &[(&String, Reach)]) -> Accessible {
        let actions = reaches
            .iter()
            .filter(|(action, reach)| self.granted.has(action) && reach.allows(self.granted.number))
            .map(|(action, _)| (*action).clone())
            .collect();
        Accessible {
            id: self.resource_id,
            actions,
        }
    }
}

struct Wanted<'a> {
    kind: &'a str,
    action: &'a str,
    sees: &'a str,
    after: &'a str,
    limit: usize,
}

fn check_page(kind: &str, after: Option<&str>, limit: usize) -> Result<()> {
    check_reference(kind, after.unwrap_or("first"))?;
    if (1..=MAX_PAGE).contains(&limit) {
        Ok(())
    } else {
        Err(Error::Limit(format!(
            "a page holds 1 to {MAX_PAGE} resources"
        )))
    }
}

fn page(mut rows: Vec<Row>, limit: usize, reaches: &[(&String, Reach)]) -> AccessiblePage {
    let has_more = rows.len() > limit;
    rows.truncate(limit);
    let next = rows
        .last()
        .filter(|_| has_more)
        .map(|row| row.resource_id.clone());
    AccessiblePage {
        resources: rows
            .into_iter()
            .map(|row| row.accessible(reaches))
            .collect(),
        next,
    }
}

fn denied_on<'a>(reaches: &'a [(&String, Reach)], action: &str) -> Option<&'a HashSet<i64>> {
    match reaches.iter().find(|(known, _)| *known == action) {
        Some((_, Reach::Except(denied))) => Some(denied),
        _ => None,
    }
}

async fn accessible_rows(
    conn: &mut PgConnection,
    (invocation, user): (&Call, i64),
    wanted: &Wanted<'_>,
    denied: Vec<i64>,
) -> std::result::Result<Vec<Row>, sqlx::Error> {
    let one_more = i64::try_from(wanted.limit + 1).unwrap_or(i64::MAX);
    sqlx::query_as(ACCESSIBLE)
        .bind(&invocation.tenant)
        .bind(&invocation.plugin)
        .bind(wanted.kind)
        .bind(user)
        .bind(wanted.after)
        .bind(wanted.action)
        .bind(denied)
        .bind(one_more)
        .bind(wanted.sees)
        .fetch_all(conn)
        .await
}

impl Resources {
    pub async fn accessible(
        &self,
        invocation: &Call,
        kind: &str,
        action: &str,
        after: Option<&str>,
        limit: usize,
    ) -> Result<AccessiblePage> {
        check_page(kind, after, limit)?;
        let user = self.rights.person(invocation).await?;
        let mut conn = self.reading(invocation, About::Anything).await?;
        self.accessible_on(&mut conn, invocation, user, (kind, action, after, limit))
            .await
    }

    pub async fn accessible_on(
        &self,
        conn: &mut PgConnection,
        invocation: &Call,
        user: i64,
        (kind, action, after, limit): (&str, &str, Option<&str>, usize),
    ) -> Result<AccessiblePage> {
        check_page(kind, after, limit)?;
        let declared = declared_on(conn, invocation, kind).await?;
        declared.require_known(action)?;
        let lens = PluginLens::load(conn, user).await.map_err(unavailable)?;
        let reaches: Vec<(&String, Reach)> = declared
            .actions()
            .iter()
            .map(|known| (known, lens.reach(&invocation.plugin, kind, known)))
            .collect();
        let Some(sees) = declared.sees() else {
            return Ok(AccessiblePage::default());
        };
        let wanted = Wanted {
            kind,
            action,
            sees,
            after: after.unwrap_or_default(),
            limit,
        };
        let rows = match (denied_on(&reaches, action), denied_on(&reaches, sees)) {
            (Some(of_action), Some(of_sight)) => {
                let denied = of_action.union(of_sight).copied().collect();
                accessible_rows(conn, (invocation, user), &wanted, denied).await?
            }
            _ => Vec::new(),
        };
        Ok(page(rows, limit, &reaches))
    }
}
