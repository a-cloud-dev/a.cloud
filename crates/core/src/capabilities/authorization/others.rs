use super::Resources;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use super::declared::Declared;
use super::people::PersonActions;
use super::visible::{Audience, Declarations};
use super::{Resource, check_reference, owned, unavailable};
use crate::capabilities::identity::MAX_LOOKUP;
use crate::capabilities::identity::asking;
use crate::capabilities::{CapabilityError, CapabilityResult, Invocation};
use crate::iam::plugin::{Granted, Key, PluginRules, Shows};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveSubject {
    pub kind: String,
    pub id: String,
}

const PEOPLE: &str = "SELECT a.place, u.id AS person,
    ARRAY(SELECT group_id FROM group_members WHERE user_id = u.id) AS groups,
    r.number, coalesce(r.owner_id = u.id, false) AS is_owner,
    ARRAY(SELECT DISTINCT unnest(s.actions) FROM plugin_resource_shares s
          WHERE s.tenant = r.tenant AND s.plugin_id = r.plugin_id AND s.kind = r.kind
            AND s.resource_id = r.resource_id
            AND (s.everyone OR s.user_id = u.id
                 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = u.id))
    ) AS actions
FROM unnest($1::text[], $2::text[], $3::text[], $4::text[], $5::bigint[])
    WITH ORDINALITY AS a (tenant, plugin_id, kind, resource_id, person, place)
JOIN plugin_resources r USING (tenant, plugin_id, kind, resource_id)
JOIN users u ON u.id = a.person AND NOT u.is_disabled
ORDER BY u.id";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Claim<'a> {
    pub(super) tenant: &'a str,
    pub(super) plugin: &'a str,
    pub(super) kind: &'a str,
    pub(super) id: &'a str,
    pub(super) person: i64,
}

pub(super) async fn people_claiming(
    conn: &mut PgConnection,
    claims: &[Claim<'_>],
) -> Result<Vec<Person>, sqlx::Error> {
    if claims.is_empty() {
        return Ok(Vec::new());
    }
    let column = |of: fn(&Claim<'_>) -> String| claims.iter().map(of).collect::<Vec<_>>();
    sqlx::query_as(PEOPLE)
        .bind(column(|claim| claim.tenant.to_owned()))
        .bind(column(|claim| claim.plugin.to_owned()))
        .bind(column(|claim| claim.kind.to_owned()))
        .bind(column(|claim| claim.id.to_owned()))
        .bind(claims.iter().map(|claim| claim.person).collect::<Vec<_>>())
        .fetch_all(conn)
        .await
}

pub(super) const REGISTERED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_resources
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4)";

const WATCHED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_resources
        WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4),
    EXISTS (SELECT 1 FROM users WHERE id = $5 AND NOT is_disabled)";

#[derive(Debug, Clone, Copy)]
pub struct Watcher<'a> {
    pub tenant: &'a str,
    pub plugin: &'a str,
    pub user: i64,
}

#[derive(sqlx::FromRow)]
pub(super) struct Person {
    pub(super) place: i64,
    person: i64,
    groups: Vec<i64>,
    #[sqlx(flatten)]
    granted: Granted,
}

impl Person {
    pub(super) fn may(
        &self,
        rules: &PluginRules,
        resource: &Resource,
        kind: Shows<'_>,
        action: &str,
    ) -> bool {
        let key = Key {
            number: self.granted.number,
            plugin: &resource.owner,
            kind: &resource.kind,
        };
        rules
            .lens(self.person, &self.groups)
            .holds(key, kind, &self.granted, action)
    }

    pub(super) fn is_kept_out(
        &self,
        rules: &PluginRules,
        resource: &Resource,
        action: &str,
    ) -> bool {
        let key = Key {
            number: self.granted.number,
            plugin: &resource.owner,
            kind: &resource.kind,
        };
        !rules
            .lens(self.person, &self.groups)
            .permits(key, action, true)
    }

    pub(super) fn sees(
        &self,
        rules: &PluginRules,
        resource: &Resource,
        declared: &Declared,
    ) -> bool {
        declared
            .sees()
            .is_some_and(|action| self.may(rules, resource, declared.shows(), action))
    }

    pub(super) fn actions(
        &self,
        rules: &PluginRules,
        resource: &Resource,
        declared: &Declared,
    ) -> PersonActions {
        let held = |action: &&String| self.may(rules, resource, declared.shows(), action);
        PersonActions {
            person: self.person.to_string(),
            actions: declared.actions().iter().filter(held).cloned().collect(),
        }
    }
}

pub(super) fn one_sees<'a>(
    people: impl IntoIterator<Item = &'a Person>,
    rules: &PluginRules,
    resource: &Resource,
    declared: &Declared,
) -> bool {
    people
        .into_iter()
        .any(|person| person.sees(rules, resource, declared))
}

fn require_a_right(
    found: &[Person],
    rules: &PluginRules,
    resource: &Resource,
    asked: (Option<i64>, &Declared),
) -> CapabilityResult<()> {
    let (Some(caller), declared) = asked else {
        return Ok(());
    };
    let of_caller = found.iter().filter(|person| person.person == caller);
    if one_sees(of_caller, rules, resource, declared) {
        Ok(())
    } else {
        Err(CapabilityError::NotFound)
    }
}

impl Resources {
    pub async fn allowed(
        &self,
        invocation: &Invocation,
        kind: &str,
        id: &str,
        action: &str,
        people: &[String],
    ) -> CapabilityResult<Vec<String>> {
        check_reference(kind, id)?;
        if people.len() > MAX_LOOKUP {
            return Err(CapabilityError::Limit(format!(
                "at most {MAX_LOOKUP} people in one question"
            )));
        }
        let user = asking(&mut *self.db.acquire().await?, invocation).await?;
        let declared = self.declared(invocation, kind).await?;
        declared.require_known(action)?;
        let resource = owned(invocation, kind, id);
        let asked: Vec<i64> = people.iter().filter_map(|id| id.parse().ok()).collect();
        let rules = PluginRules::load(&self.db).await.map_err(unavailable)?;
        let found = self
            .people_on(&invocation.tenant, &resource, &asked, user)
            .await?;
        require_a_right(&found, &rules, &resource, (user, &declared))?;
        Ok(found
            .iter()
            .filter(|person| asked.contains(&person.person))
            .filter(|person| person.may(&rules, &resource, declared.shows(), action))
            .map(|person| person.person.to_string())
            .collect())
    }

    pub async fn may_watch(
        &self,
        watcher: Watcher<'_>,
        subject: &LiveSubject,
    ) -> CapabilityResult<bool> {
        let audience = Audience {
            tenant: watcher.tenant,
            plugin: watcher.plugin,
            digest: None,
        };
        let (registered, enabled): (bool, bool) = sqlx::query_as(WATCHED)
            .bind(watcher.tenant)
            .bind(watcher.plugin)
            .bind(&subject.kind)
            .bind(&subject.id)
            .bind(watcher.user)
            .fetch_one(&self.db)
            .await?;
        if !(registered && enabled) {
            return Ok(enabled);
        }
        let rules = PluginRules::load(&self.db).await.map_err(unavailable)?;
        let subject = [(subject.kind.clone(), subject.id.clone())];
        let seeing = audience
            .who_sees(
                &mut *self.db.acquire().await?,
                &rules,
                &mut Declarations::default(),
                &subject,
                &[watcher.user],
            )
            .await?;
        Ok(seeing.contains(&watcher.user))
    }

    pub(super) async fn people_on(
        &self,
        tenant: &str,
        resource: &Resource,
        asked: &[i64],
        caller: Option<i64>,
    ) -> Result<Vec<Person>, sqlx::Error> {
        let wanted: BTreeSet<i64> = asked.iter().copied().chain(caller).collect();
        let claims: Vec<Claim<'_>> = wanted
            .into_iter()
            .map(|person| Claim {
                tenant,
                plugin: &resource.owner,
                kind: &resource.kind,
                id: &resource.id,
                person,
            })
            .collect();
        people_claiming(&mut *self.db.acquire().await?, &claims).await
    }
}
