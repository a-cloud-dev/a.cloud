mod declared;
mod explain;
mod reach;
mod rights;

use sqlx::types::Json;
use sqlx::{PgConnection, PgPool};

use crate::Result;
use acloud_people::rules::{
    Kind, Resource, Rule, Source, Step, Target, Verdict, action_id, applies_to, apply_rules, step,
};

pub use declared::PluginKind;
pub(crate) use declared::{
    KindsOf, LiveRights, Shown, active_kinds, declared_kinds, kind_of, kinds_of,
};
pub use explain::Targets;
pub(crate) use reach::{PluginRules, Reach};
pub use rights::AppRights;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Key<'a> {
    pub number: i64,
    pub plugin: &'a str,
    pub kind: &'a str,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub(crate) struct Granted {
    pub number: i64,
    pub is_owner: bool,
    pub actions: Vec<String>,
    #[sqlx(default)]
    pub declared: Option<Json<serde_json::Value>>,
}

impl Granted {
    pub(crate) fn has(&self, action: &str) -> bool {
        self.is_owner || self.actions.iter().any(|held| held == action)
    }

    pub(crate) fn holds_nothing(&self) -> bool {
        !self.is_owner && self.actions.is_empty()
    }
}

const GRANTED: &str = "SELECT r.number, coalesce(r.owner_id = $5, false) AS is_owner,
    ARRAY(SELECT DISTINCT unnest(s.actions) FROM plugin_resource_shares s
          WHERE s.tenant = r.tenant AND s.plugin_id = r.plugin_id AND s.kind = r.kind
            AND s.resource_id = r.resource_id
            AND (s.everyone OR s.user_id = $5
                 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $5))
    ) AS actions,
    (SELECT d FROM plugin_component_artifacts a,
            jsonb_array_elements(coalesce(a.manifest_json -> 'resources', '[]')) AS d
        WHERE a.plugin_id = r.plugin_id AND d ->> 'kind' = r.kind
            AND a.digest = coalesce($6, (SELECT m.digest FROM plugin_component_live_members m
                JOIN plugin_component_scopes c
                    ON c.scope = m.scope AND c.active_generation = m.generation
                WHERE m.plugin_id = r.plugin_id
                ORDER BY m.scope = r.tenant DESC, m.scope LIMIT 1))
        LIMIT 1) AS declared
FROM plugin_resources r
WHERE r.tenant = $1 AND r.plugin_id = $2 AND r.kind = $3 AND r.resource_id = $4";

pub(crate) struct Lookup<'a> {
    pub tenant: &'a str,
    pub plugin: &'a str,
    pub kind: &'a str,
    pub id: &'a str,
    pub digest: Option<&'a str>,
}

pub(crate) async fn granted(
    connection: &mut PgConnection,
    resource: &Lookup<'_>,
    user: i64,
) -> std::result::Result<Option<Granted>, sqlx::Error> {
    sqlx::query_as(GRANTED)
        .bind(resource.tenant)
        .bind(resource.plugin)
        .bind(resource.kind)
        .bind(resource.id)
        .bind(user)
        .bind(resource.digest)
        .fetch_optional(connection)
        .await
}

pub(crate) type Shows<'a> = (&'a [String], Option<&'a str>);

pub(crate) struct PluginLens {
    rules: Vec<Rule>,
}

impl PluginLens {
    pub(crate) async fn load(db: &PgPool, user: i64) -> Result<Self> {
        Self::load_on(&mut *db.acquire().await?, user).await
    }

    pub(crate) async fn load_on(c: &mut PgConnection, user: i64) -> Result<Self> {
        let rules = PluginRules::load(&mut *c).await?;
        if rules.is_empty() {
            return Ok(rules.lens(user, &[]));
        }
        let groups: Vec<i64> =
            sqlx::query_scalar("SELECT group_id FROM group_members WHERE user_id = $1")
                .bind(user)
                .fetch_all(c)
                .await?;
        Ok(rules.lens(user, &groups))
    }

    pub(super) fn verdict(&self, key: Key<'_>, action: &str, granted: bool) -> (bool, Vec<Step>) {
        let id = action_id(key.plugin, key.kind, action);
        let resource = Resource {
            kind: Kind::Plugin,
            id: key.number,
        };
        let matching: Vec<&Rule> = self
            .rules
            .iter()
            .filter(|rule| applies_to(rule, &id, resource))
            .collect();
        let target = Target {
            action: &id,
            grantable: false,
            role: None,
        };
        apply_rules(&matching, &target, base(&id, granted))
    }

    pub(crate) fn permits(&self, key: Key<'_>, action: &str, granted: bool) -> bool {
        self.verdict(key, action, granted).0
    }

    pub(crate) fn holds(
        &self,
        key: Key<'_>,
        (actions, sees): Shows<'_>,
        granted: &Granted,
        action: &str,
    ) -> bool {
        let may = |asked: &str| self.permits(key, asked, granted.has(asked));
        actions.iter().any(|known| known == action) && sees.is_some_and(may) && may(action)
    }
}

fn base(id: &str, granted: bool) -> (bool, Step) {
    let (verdict, detail) = if granted {
        (
            Verdict::Allow,
            format!("a grant on the resource includes {id}"),
        )
    } else {
        (
            Verdict::Deny,
            format!("no grant on the resource includes {id}"),
        )
    };
    (granted, step(Source::Grant, verdict, detail, None))
}
