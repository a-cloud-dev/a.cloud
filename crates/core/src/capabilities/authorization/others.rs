use super::declared::Declared;
use super::{Resource, check_reference, owned, unavailable};
use crate::capabilities::identity::MAX_LOOKUP;
use crate::capabilities::live::LiveSubject;
use crate::capabilities::{Capabilities, CapabilityError, CapabilityResult, Invocation};
use crate::iam::plugin::{Granted, Key, PluginRules, declared_kinds};

const PEOPLE: &str = "SELECT u.id AS person,
    ARRAY(SELECT group_id FROM group_members WHERE user_id = u.id) AS groups,
    r.number, coalesce(r.owner_id = u.id, false) AS is_owner,
    ARRAY(SELECT DISTINCT unnest(s.actions) FROM plugin_resource_shares s
          WHERE s.tenant = r.tenant AND s.plugin_id = r.plugin_id AND s.kind = r.kind
            AND s.resource_id = r.resource_id
            AND (s.everyone OR s.user_id = u.id
                 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = u.id))
    ) AS actions
FROM plugin_resources r JOIN users u ON u.id = ANY($5) AND NOT u.is_disabled
WHERE r.tenant = $1 AND r.plugin_id = $2 AND r.kind = $3 AND r.resource_id = $4
ORDER BY u.id";

pub(super) const REGISTERED: &str = "SELECT EXISTS (SELECT 1 FROM plugin_resources
    WHERE tenant = $1 AND plugin_id = $2 AND kind = $3 AND resource_id = $4)";

#[derive(Debug, Clone, Copy)]
pub struct Watcher<'a> {
    pub tenant: &'a str,
    pub plugin: &'a str,
    pub digest: &'a str,
    pub user: i64,
}

#[derive(sqlx::FromRow)]
pub(super) struct Person {
    person: i64,
    groups: Vec<i64>,
    #[sqlx(flatten)]
    granted: Granted,
}

impl Person {
    pub(super) fn may(&self, rules: &PluginRules, resource: &Resource, action: &str) -> bool {
        let key = Key {
            number: self.granted.number,
            plugin: &resource.owner,
            kind: &resource.kind,
        };
        rules
            .lens(self.person, &self.groups)
            .permits(key, action, self.granted.has(action))
    }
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
    let holds_one = found.iter().any(|person| {
        person.person == caller
            && declared
                .actions()
                .iter()
                .any(|action| person.may(rules, resource, action))
    });
    if holds_one {
        Ok(())
    } else {
        Err(CapabilityError::Denied)
    }
}

impl Capabilities {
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
        let user = self.asking(invocation).await?;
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
            .filter(|person| person.may(&rules, &resource, action))
            .map(|person| person.person.to_string())
            .collect())
    }

    pub async fn may_watch(
        &self,
        watcher: Watcher<'_>,
        subject: &LiveSubject,
    ) -> CapabilityResult<bool> {
        let registered: bool = sqlx::query_scalar(REGISTERED)
            .bind(watcher.tenant)
            .bind(watcher.plugin)
            .bind(&subject.kind)
            .bind(&subject.id)
            .fetch_one(&self.db)
            .await?;
        if !registered {
            return Ok(true);
        }
        let resource = Resource {
            owner: watcher.plugin.to_owned(),
            kind: subject.kind.clone(),
            id: subject.id.clone(),
        };
        let actions = declared_kinds(&self.db, watcher.plugin, watcher.digest)
            .await?
            .into_iter()
            .find(|found| found.kind == subject.kind)
            .map(|found| found.actions)
            .unwrap_or_default();
        let rules = PluginRules::load(&self.db).await.map_err(unavailable)?;
        let found = self
            .people_on(watcher.tenant, &resource, &[watcher.user], None)
            .await?;
        Ok(found.iter().any(|person| {
            actions
                .iter()
                .any(|action| person.may(&rules, &resource, action))
        }))
    }

    pub(super) async fn people_on(
        &self,
        tenant: &str,
        resource: &Resource,
        asked: &[i64],
        caller: Option<i64>,
    ) -> Result<Vec<Person>, sqlx::Error> {
        let mut wanted = asked.to_vec();
        wanted.extend(caller);
        sqlx::query_as(PEOPLE)
            .bind(tenant)
            .bind(&resource.owner)
            .bind(&resource.kind)
            .bind(&resource.id)
            .bind(wanted)
            .fetch_all(&self.db)
            .await
    }
}
