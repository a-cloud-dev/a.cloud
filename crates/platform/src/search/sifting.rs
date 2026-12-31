use acloud_core::sources::apps::visible_entries;
use acloud_rights::{Call as Invocation, Error as CapabilityError, Result as CapabilityResult};
use acloud_search::{Wording, matching};
use sqlx::PgConnection;

use crate::search::finding::{Finding, MAX_QUERY_CHARS, unavailable};

const SIFTED: &str = include_str!("../../sql/sifted_entries.sql");
const MAX_IDS: usize = 100;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Sifted {
    pub matching: Vec<String>,
    pub not_matching: Vec<String>,
}

fn sifting(query: &str, ids: &[String]) -> CapabilityResult<Wording> {
    if ids.len() > MAX_IDS {
        return Err(CapabilityError::Limit("100 ids at most at once".into()));
    }
    if query.chars().count() > MAX_QUERY_CHARS {
        let message = "a query has 200 characters at most";
        return Err(CapabilityError::Limit(message.into()));
    }
    let wording = Wording::of(query);
    if matching(&wording.names).is_empty() {
        let message = "the query names no word to look for";
        return Err(CapabilityError::Invalid(message.into()));
    }
    Ok(wording)
}

impl Finding {
    pub(crate) async fn sift(
        &self,
        db: &mut PgConnection,
        by: &Invocation,
        query: &str,
        ids: &[String],
    ) -> CapabilityResult<Sifted> {
        let user = self.rights.person(by).await?;
        let wording = sifting(query, ids)?;
        let rows: Vec<(i64, String, bool)> = sqlx::query_as(SIFTED)
            .bind(&by.tenant)
            .bind(&by.plugin)
            .bind(ids)
            .bind(&wording.text)
            .bind(matching(&wording.names))
            .bind(&wording.phrases)
            .bind(&wording.unwanted)
            .fetch_all(&mut *db)
            .await?;
        let numbers: Vec<i64> = rows.iter().map(|row| row.0).collect();
        let seen = visible_entries(db, user, &numbers)
            .await
            .map_err(unavailable)?;
        let shown = rows.into_iter().filter(|row| seen.contains(&row.0));
        let (matching, others): (Vec<_>, Vec<_>) = shown.partition(|row| row.2);
        let ids = |rows: Vec<(i64, String, bool)>| rows.into_iter().map(|row| row.1).collect();
        Ok(Sifted {
            matching: ids(matching),
            not_matching: ids(others),
        })
    }
}
