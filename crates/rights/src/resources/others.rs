use super::Resources;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;

use super::declared::Declared;
use super::people::PersonActions;
use super::visible::{Audience, Declarations};
use super::{About, Resource, check_reference, owned, unavailable};
use crate::identity::{MAX_LOOKUP, speakable};
use crate::lens::{Granted, Key, PluginRules, Shows};
use crate::{Call, Error, Result};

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
pub struct Claim<'a> {
    pub tenant: &'a str,
    pub plugin: &'a str,
    pub kind: &'a str,
    pub id: &'a str,
    pub person: i64,
}

pub async fn people_claiming(
    conn: &mut PgConnection,
    claims: &[Claim<'_>],
) -> std::result::Result<Vec<Person>, sqlx::Error> {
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
pub struct Person {
    pub place: i64,
    person: i64,
    groups: Vec<i64>,
    #[sqlx(flatten)]
    granted: Granted,
}

impl Person {
    pub fn may(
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

    pub fn is_kept_out(&self, rules: &PluginRules, resource: &Resource, action: &str) -> bool {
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
) -> Result<()> {
    let (Some(caller), declared) = asked else {
        return Ok(());
    };
    let of_caller = found.iter().filter(|person| person.person == caller);
    if one_sees(of_caller, rules, resource, declared) {
        Ok(())
    } else {
        Err(Error::NotFound)
    }
}

impl Resources {
    pub async fn speakable_count(
        &self,
        invocation: &Call,
        people: &[i64],
        about: About<'_>,
    ) -> Result<usize> {
        let caller = self.rights.asking(invocation).await?;
        let mut connection = self.reading(invocation, about).await?;
        let asked = people.to_vec();
        let told = speakable(&self.rights, &mut connection, invocation, caller, asked).await?;
        Ok(told.len())
    }

    pub async fn allowed(
        &self,
        invocation: &Call,
        kind: &str,
        id: &str,
        action: &str,
        people: &[String],
    ) -> Result<Vec<String>> {
        check_reference(kind, id)?;
        if people.len() > MAX_LOOKUP {
            return Err(Error::Limit(format!(
                "at most {MAX_LOOKUP} people in one question"
            )));
        }
        let user = self.rights.asking(invocation).await?;
        let about = About::PeopleOf { kind, id };
        let mut connection = self.reading(invocation, about).await?;
        self.allowed_on(
            &mut connection,
            invocation,
            user,
            (kind, id, action),
            people,
        )
        .await
    }

    pub async fn allowed_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        user: Option<i64>,
        (kind, id, action): (&str, &str, &str),
        people: &[String],
    ) -> Result<Vec<String>> {
        check_reference(kind, id)?;
        let declared = self.declared(connection, invocation, kind).await?;
        declared.require_known(action)?;
        let resource = owned(invocation, kind, id);
        let asked: Vec<i64> = people.iter().filter_map(|id| id.parse().ok()).collect();
        let rules = PluginRules::load(&mut *connection)
            .await
            .map_err(unavailable)?;
        let found = people_on(connection, &invocation.tenant, &resource, &asked, user).await?;
        require_a_right(&found, &rules, &resource, (user, &declared))?;
        let holding = found
            .iter()
            .filter(|person| asked.contains(&person.person))
            .filter(|person| person.may(&rules, &resource, declared.shows(), action))
            .map(|person| person.person)
            .collect();
        let told = speakable(&self.rights, connection, invocation, user, holding).await?;
        Ok(told.iter().map(i64::to_string).collect())
    }

    pub async fn may_watch(&self, watcher: Watcher<'_>, subject: &LiveSubject) -> Result<bool> {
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
}

pub(super) async fn people_on(
    connection: &mut PgConnection,
    tenant: &str,
    resource: &Resource,
    asked: &[i64],
    caller: Option<i64>,
) -> std::result::Result<Vec<Person>, sqlx::Error> {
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
    people_claiming(connection, &claims).await
}
