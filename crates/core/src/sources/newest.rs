use std::collections::BTreeSet;

use acloud_base::Result;
use acloud_rights::lens::{Opened, PluginLens};
use acloud_search::{Wording, matching};
use serde_json::Value;
use sqlx::PgConnection;

const FEW_DOCS: &str = include_str!("../../sql/plugins/named_or_worded_docs.sql");
const NEWEST: &str = include_str!("../../sql/plugins/newest_entries.sql");
const MOST_OF_FEW: usize = 2_000;
const WALKED: i64 = 2_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub changed_at: i64,
    pub id: i64,
}

impl Position {
    pub const START: Self = Self {
        changed_at: i64::MAX,
        id: i64::MAX,
    };
}

pub struct Asked {
    pub user: i64,
    pub tenant: String,
    pub plugin: String,
    pub wording: Wording,
    pub about: Option<Value>,
}

pub struct Newest {
    asked: Asked,
    beginnings: String,
    opened: Opened,
    few: Option<Vec<i64>>,
}

pub struct Step {
    pub hits: Vec<Position>,
    pub goes_on_after: Option<Position>,
}

impl Newest {
    pub async fn open(connection: &mut PgConnection, asked: Asked) -> Result<Self> {
        let beginnings = matching(&asked.wording.names);
        let docs: Vec<i64> = sqlx::query_scalar(FEW_DOCS)
            .bind(&beginnings)
            .bind(&asked.wording.text)
            .bind(count(MOST_OF_FEW + 1))
            .fetch_all(&mut *connection)
            .await?;
        let is_few = docs.len() <= MOST_OF_FEW;
        let few = is_few.then(|| docs.into_iter().collect::<BTreeSet<_>>());
        Ok(Self {
            opened: PluginLens::load(connection, asked.user).await?.opened(),
            few: few.map(|docs| docs.into_iter().collect()),
            beginnings,
            asked,
        })
    }

    pub async fn step(
        &self,
        connection: &mut PgConnection,
        after: Position,
        most: usize,
    ) -> Result<Step> {
        let Asked {
            user,
            tenant,
            plugin,
            wording,
            about,
        } = &self.asked;
        let rows: Vec<(i64, i64, bool)> = sqlx::query_as(NEWEST)
            .bind(tenant)
            .bind(plugin)
            .bind(user)
            .bind(&self.opened.plugins)
            .bind(&self.opened.numbers)
            .bind(after.changed_at)
            .bind(after.id)
            .bind(&self.beginnings)
            .bind(&wording.text)
            .bind(about)
            .bind(&wording.phrases)
            .bind(&wording.unwanted)
            .bind(&self.few)
            .bind(WALKED)
            .bind(count(most + 1))
            .fetch_all(connection)
            .await?;
        Ok(step(&rows, most))
    }
}

fn count(number: usize) -> i64 {
    i64::try_from(number).unwrap_or(i64::MAX)
}

fn step(rows: &[(i64, i64, bool)], most: usize) -> Step {
    let places = |wanted: bool| {
        let chosen = rows.iter().filter(move |row| row.2 == wanted);
        chosen.map(|&(id, changed_at, _)| Position { changed_at, id })
    };
    let mut hits: Vec<Position> = places(true).collect();
    if hits.len() <= most {
        return Step {
            hits,
            goes_on_after: places(false).next(),
        };
    }
    hits.truncate(most);
    Step {
        goes_on_after: hits.last().copied(),
        hits,
    }
}
