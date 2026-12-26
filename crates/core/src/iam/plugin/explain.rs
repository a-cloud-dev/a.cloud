use super::super::Iam;
use super::super::evaluate::Decision;
use super::super::explain::Holding;
use super::super::model::{Effect, Kind, Ladder, Resource};
use super::{Granted, Key, Lookup, PluginKind, PluginLens, granted, kind_of, parse_action};
use crate::{Error, Result};

const CHOICES: i64 = 1000;

#[derive(sqlx::FromRow)]
struct Found {
    number: i64,
    tenant: String,
    plugin_id: String,
    kind: String,
    resource_id: String,
}

const FOUND: &str = "SELECT number, tenant, plugin_id, kind, resource_id FROM plugin_resources";

impl Found {
    fn key(&self) -> Key<'_> {
        Key {
            number: self.number,
            plugin: &self.plugin_id,
            kind: &self.kind,
        }
    }

    fn label(&self) -> String {
        format!(
            "{} {} {} ({})",
            self.plugin_id, self.kind, self.resource_id, self.tenant
        )
    }
}

const DISABLED: &str = "SELECT is_disabled FROM users WHERE id = $1";

fn standing(held: &Granted) -> &'static str {
    if held.is_owner { "owner" } else { "member" }
}

fn invalid_rule(reason: &str) -> Error {
    Error::invalid("actions", reason)
}

fn declares(kinds: &[PluginKind], action: (&str, &str, &str)) -> bool {
    kinds.iter().any(|found| {
        found.plugin == action.0
            && found.kind == action.1
            && found.actions.iter().any(|known| known == action.2)
    })
}

impl Iam {
    pub(in crate::iam) async fn check_plugin_rule(
        &self,
        actions: &[String],
        effect: Effect,
        scope: Option<Resource>,
    ) -> Result<Ladder> {
        if effect == Effect::Allow {
            return Err(invalid_rule(
                "rights on plugin resources cannot be granted by a rule",
            ));
        }
        let kinds = self.plugin_kinds().await?;
        let mut targets = Vec::new();
        for id in actions {
            let action = parse_action(id)
                .filter(|action| declares(&kinds, *action))
                .ok_or_else(|| invalid_rule("this is not an action of an active plugin"))?;
            targets.push((action.0, action.1));
        }
        targets.dedup();
        let [(plugin, kind)] = targets.as_slice() else {
            return Err(invalid_rule(
                "use actions of one kind of one plugin per rule",
            ));
        };
        if let Some(scope) = scope {
            let matches = scope.kind == Kind::Plugin
                && self
                    .plugin_resource(scope.id)
                    .await?
                    .is_some_and(|found| found.plugin_id == *plugin && found.kind == *kind);
            if !matches {
                return Err(Error::invalid("scope", "use a resource of this kind"));
            }
        }
        Ok(Ladder::Plugins)
    }

    async fn plugin_resource(&self, number: i64) -> Result<Option<Found>> {
        Ok(sqlx::query_as(&format!("{FOUND} WHERE number = $1"))
            .bind(number)
            .fetch_optional(&self.db)
            .await?)
    }

    async fn plugin_grant(&self, user: i64, found: &Found) -> Result<Granted> {
        let lookup = Lookup {
            tenant: &found.tenant,
            plugin: &found.plugin_id,
            kind: &found.kind,
            id: &found.resource_id,
            digest: None,
        };
        let mut connection = self.db.acquire().await?;
        let mut held = granted(&mut connection, &lookup, user)
            .await?
            .ok_or(Error::NotFound)?;
        let disabled: Option<bool> = sqlx::query_scalar(DISABLED)
            .bind(user)
            .fetch_optional(&mut *connection)
            .await?;
        if disabled != Some(false) {
            held.is_owner = false;
            held.actions = Vec::new();
        }
        Ok(held)
    }

    pub(in crate::iam) async fn decide_plugin(
        &self,
        user: i64,
        action: &str,
        resource: Resource,
    ) -> Result<Decision> {
        self.counters().check();
        let found = self
            .plugin_resource(resource.id)
            .await?
            .ok_or(Error::NotFound)?;
        let (_, _, verb) = parse_action(action)
            .filter(|(plugin, kind, _)| *plugin == found.plugin_id && *kind == found.kind)
            .ok_or_else(|| {
                Error::invalid("action", "this action does not apply to the resource")
            })?;
        let held = self.plugin_grant(user, &found).await?;
        let lens = PluginLens::load(&mut *self.db.acquire().await?, user).await?;
        let kind = kind_of(&found.plugin_id, held.declared.as_ref());
        let (_, mut steps) = lens.verdict(found.key(), verb, held.has(verb));
        let allowed = kind
            .as_ref()
            .is_some_and(|kind| lens.holds(found.key(), kind.shows(), &held, verb));
        let sees = kind.as_ref().and_then(|kind| kind.sees.as_deref());
        if let Some(sees) = sees.filter(|sees| *sees != verb) {
            let (may_see, sight) = lens.verdict(found.key(), sees, held.has(sees));
            if !may_see {
                steps.extend(sight);
            }
        }
        let hidden = held.holds_nothing();
        Ok(Decision {
            allowed,
            hidden,
            role: (!hidden).then(|| standing(&held).to_owned()),
            steps,
        })
    }

    pub(in crate::iam) async fn plugin_label(&self, number: i64) -> Result<String> {
        let found = self.plugin_resource(number).await?.ok_or(Error::NotFound)?;
        Ok(found.label())
    }

    pub(in crate::iam) async fn plugin_choices(&self) -> Result<Vec<(Resource, String)>> {
        let rows: Vec<Found> = sqlx::query_as(&format!("{FOUND} ORDER BY number LIMIT $1"))
            .bind(CHOICES)
            .fetch_all(&self.db)
            .await?;
        Ok(rows
            .iter()
            .map(|found| (plugin_reference(found.number), found.label()))
            .collect())
    }

    pub(in crate::iam) async fn plugin_resources_of(&self, user: i64) -> Result<Vec<Resource>> {
        let numbers: Vec<i64> = sqlx::query_scalar(
            "SELECT number FROM plugin_resources r WHERE r.owner_id = $1
             UNION
             SELECT r.number FROM plugin_resources r
             JOIN plugin_resource_shares s USING (tenant, plugin_id, kind, resource_id)
             WHERE s.everyone OR s.user_id = $1
                OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $1)
             ORDER BY 1 LIMIT $2",
        )
        .bind(user)
        .bind(CHOICES)
        .fetch_all(&self.db)
        .await?;
        Ok(numbers.into_iter().map(plugin_reference).collect())
    }

    pub(in crate::iam) async fn plugin_holding(
        &self,
        user: i64,
        resource: Resource,
    ) -> Result<Option<Holding>> {
        let Some(found) = self.plugin_resource(resource.id).await? else {
            return Ok(None);
        };
        let held = self.plugin_grant(user, &found).await?;
        let Some(kind) = kind_of(&found.plugin_id, held.declared.as_ref()) else {
            return Ok(None);
        };
        let actions = if held.is_owner {
            kind.actions.clone()
        } else {
            held.actions.clone()
        };
        let lens = PluginLens::load(&mut *self.db.acquire().await?, user).await?;
        let (allowed, denied) = actions
            .into_iter()
            .partition(|action| lens.holds(found.key(), kind.shows(), &held, action));
        Ok(Some(Holding {
            label: found.label(),
            resource,
            role: standing(&held).to_owned(),
            allowed,
            denied,
        }))
    }
}

fn plugin_reference(number: i64) -> Resource {
    Resource {
        kind: Kind::Plugin,
        id: number,
    }
}
