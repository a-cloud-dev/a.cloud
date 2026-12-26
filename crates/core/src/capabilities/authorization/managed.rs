use sqlx::PgConnection;

use super::{Resource, SHARE_ACTION};
use crate::Result;
use crate::iam::plugin::{Granted, Key, PluginKind, PluginRules, Shown};

const MAY_SHARE: &str = include_str!("../../../sql/plugins/may_share.sql");

const AT_A_TIME: usize = 100;

#[derive(sqlx::FromRow)]
struct Candidate {
    person: i64,
    groups: Vec<i64>,
    #[sqlx(flatten)]
    granted: Granted,
}

pub(super) struct Managed<'a> {
    pub tenant: &'a str,
    pub resource: &'a Resource,
    pub digest: Option<&'a str>,
    pub counts_disabled: bool,
}

impl Managed<'_> {
    pub(super) async fn has_manager(&self, connection: &mut PgConnection) -> Result<bool> {
        let shown = Shown {
            tenant: self.tenant,
            plugin: &self.resource.owner,
            kind: &self.resource.kind,
            digest: self.digest,
        };
        let Some(declared) = shown.declared(&mut *connection).await? else {
            return Ok(false);
        };
        let rules = PluginRules::load(&mut *connection).await?;
        let mut after = 0;
        loop {
            let found = self.candidates(connection, after).await?;
            if found.iter().any(|one| self.holds(&rules, &declared, one)) {
                return Ok(true);
            }
            match found.last() {
                Some(last) if found.len() == AT_A_TIME => after = last.person,
                _ => return Ok(false),
            }
        }
    }

    async fn candidates(
        &self,
        connection: &mut PgConnection,
        after: i64,
    ) -> Result<Vec<Candidate>> {
        Ok(sqlx::query_as(MAY_SHARE)
            .bind(self.tenant)
            .bind(&self.resource.owner)
            .bind(&self.resource.kind)
            .bind(&self.resource.id)
            .bind(after)
            .bind(self.counts_disabled)
            .bind(SHARE_ACTION)
            .bind(i64::try_from(AT_A_TIME).unwrap_or(i64::MAX))
            .fetch_all(connection)
            .await?)
    }

    fn holds(&self, rules: &PluginRules, declared: &PluginKind, one: &Candidate) -> bool {
        let key = Key {
            number: one.granted.number,
            plugin: &self.resource.owner,
            kind: &self.resource.kind,
        };
        rules
            .lens(one.person, &one.groups)
            .holds(key, declared.shows(), &one.granted, SHARE_ACTION)
    }
}
