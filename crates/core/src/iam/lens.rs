use std::collections::{BTreeSet, HashMap};

use sqlx::PgConnection;

use super::Iam;
use super::catalogue::{self, ActionDef};
use super::evaluate::{matches_subject, resolve};
use super::held::Held;
use super::model::Rule;
use super::store::read_rules;
use crate::Result;

const NODE_PREFIX: &str = "files.node.";

#[derive(Clone, Default)]
pub struct FileLens {
    rules: Vec<Rule>,
}

fn node_actions() -> impl Iterator<Item = &'static ActionDef> {
    catalogue::ACTIONS
        .iter()
        .filter(|definition| definition.id.starts_with(NODE_PREFIX))
}

impl FileLens {
    pub fn is_plain(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn effective(&self, bits: i32) -> i32 {
        if self.is_plain() {
            return bits;
        }
        let held = Held::files(bits);
        let Some(role) = held.role else {
            return 0;
        };
        let rules: Vec<&Rule> = self.rules.iter().collect();
        node_actions()
            .filter(|definition| resolve(&rules, definition, role, Some(bits)).0)
            .fold(0, |granted, definition| granted | definition.bit)
    }
}

fn about_nodes(rules: &[Rule]) -> impl Iterator<Item = &Rule> {
    rules.iter().filter(|rule| {
        rule.enabled
            && rule.scope.is_none()
            && rule
                .actions
                .iter()
                .any(|action| action.starts_with(NODE_PREFIX))
    })
}

fn seen_by(rules: &[&Rule], user: i64, groups: &[i64]) -> FileLens {
    FileLens {
        rules: rules
            .iter()
            .filter(|rule| matches_subject(rule, user, groups))
            .map(|rule| (*rule).clone())
            .collect(),
    }
}

#[derive(Default)]
pub(crate) struct Lenses {
    plain: FileLens,
    of: HashMap<i64, FileLens>,
}

impl Lenses {
    pub(crate) async fn load(conn: &mut PgConnection, people: &BTreeSet<i64>) -> Result<Self> {
        let (_, rules) = read_rules(&mut *conn).await?;
        Self::under(&rules, conn, people).await
    }

    async fn under(
        rules: &[Rule],
        conn: &mut PgConnection,
        people: &BTreeSet<i64>,
    ) -> Result<Self> {
        let relevant: Vec<&Rule> = about_nodes(rules).collect();
        if relevant.is_empty() {
            return Ok(Self::default());
        }
        let groups = groups_of(conn, people).await?;
        let lens = |person: &i64| {
            let groups = groups.get(person).map_or(&[][..], Vec::as_slice);
            (*person, seen_by(&relevant, *person, groups))
        };
        Ok(Self {
            plain: FileLens::default(),
            of: people.iter().map(lens).collect(),
        })
    }

    pub(crate) fn of(&self, person: i64) -> &FileLens {
        self.of.get(&person).unwrap_or(&self.plain)
    }
}

async fn groups_of(
    conn: &mut PgConnection,
    people: &BTreeSet<i64>,
) -> Result<HashMap<i64, Vec<i64>>> {
    let rows: Vec<(i64, i64)> =
        sqlx::query_as("SELECT user_id, group_id FROM group_members WHERE user_id = ANY($1)")
            .bind(people.iter().copied().collect::<Vec<_>>())
            .fetch_all(conn)
            .await?;
    let mut groups: HashMap<i64, Vec<i64>> = HashMap::new();
    for (person, group) in rows {
        groups.entry(person).or_default().push(group);
    }
    Ok(groups)
}

impl Iam {
    pub(crate) async fn file_lenses(
        &self,
        conn: &mut PgConnection,
        people: &BTreeSet<i64>,
    ) -> Result<Lenses> {
        let rules = self.rules_snapshot(&mut *conn).await?;
        Lenses::under(&rules, conn, people).await
    }

    pub async fn file_lens(&self, user: i64) -> Result<FileLens> {
        let snapshot = self.rules_snapshot(&self.db).await?;
        let relevant: Vec<&Rule> = about_nodes(&snapshot).collect();
        if relevant.is_empty() {
            return Ok(FileLens::default());
        }
        let groups = self.groups_for(&self.db, user, &relevant).await?;
        Ok(seen_by(&relevant, user, &groups))
    }
}
