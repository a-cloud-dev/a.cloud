use super::Resources;
use super::others::{Person, one_sees, people_on};
use super::{About, check_reference, owned, unavailable};
use crate::identity::{holds_directory, known_to_the_app};
use crate::lens::PluginRules;
use crate::{Call, Error, Result};
use sqlx::PgConnection;

pub const MAX_PEOPLE: usize = 200;

const CANDIDATES: &str = concat!(
    "SELECT ARRAY(
    SELECT users.id FROM users
    WHERE users.id > $5 AND NOT users.is_disabled
      AND (users.id = r.owner_id OR EXISTS (
          SELECT 1 FROM plugin_resource_shares s
          WHERE s.tenant = r.tenant AND s.plugin_id = r.plugin_id AND s.kind = r.kind
            AND s.resource_id = r.resource_id
            AND (s.everyone OR s.user_id = users.id
                 OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = users.id))))
      AND ($7 OR users.id = $8 OR ",
    known_to_the_app!("r.tenant", "r.plugin_id"),
    ")
    ORDER BY users.id LIMIT $6)
FROM plugin_resources r
WHERE r.tenant = $1 AND r.plugin_id = $2 AND r.kind = $3 AND r.resource_id = $4"
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonActions {
    pub person: String,
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PeoplePage {
    pub people: Vec<PersonActions>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct PeopleAsked<'a> {
    pub kind: &'a str,
    pub id: &'a str,
    pub action: Option<&'a str>,
    pub after: Option<&'a str>,
    pub limit: usize,
}

impl PeopleAsked<'_> {
    fn checked(&self) -> Result<i64> {
        check_reference(self.kind, self.id)?;
        if !(1..=MAX_PEOPLE).contains(&self.limit) {
            return Err(Error::Limit(format!(
                "a page holds 1 to {MAX_PEOPLE} people"
            )));
        }
        self.after.map_or(Ok(0), |after| {
            after
                .parse()
                .map_err(|_| Error::Invalid("the page starts after a person".into()))
        })
    }
}

impl Resources {
    pub async fn people_of(&self, invocation: &Call, asked: PeopleAsked<'_>) -> Result<PeoplePage> {
        asked.checked()?;
        let user = self.rights.asking(invocation).await?;
        let about = About::PeopleOf {
            kind: asked.kind,
            id: asked.id,
        };
        let mut connection = self.reading(invocation, about).await?;
        self.people_of_on(&mut connection, invocation, user, asked)
            .await
    }

    pub async fn people_of_on(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        user: Option<i64>,
        asked: PeopleAsked<'_>,
    ) -> Result<PeoplePage> {
        let after = asked.checked()?;
        let declared = self.declared(connection, invocation, asked.kind).await?;
        if let Some(action) = asked.action {
            declared.require_known(action)?;
        }
        let resource = owned(invocation, asked.kind, asked.id);
        let rules = PluginRules::load(&mut *connection)
            .await
            .map_err(unavailable)?;
        let caller: Vec<Person> =
            people_on(connection, &invocation.tenant, &resource, &[], user).await?;
        if user.is_some() && !one_sees(&caller, &rules, &resource, &declared) {
            return Err(Error::NotFound);
        }
        let one_more = i64::try_from(asked.limit + 1).unwrap_or(i64::MAX);
        let candidates: Option<Vec<i64>> = sqlx::query_scalar(CANDIDATES)
            .bind(&invocation.tenant)
            .bind(&resource.owner)
            .bind(&resource.kind)
            .bind(&resource.id)
            .bind(after)
            .bind(one_more)
            .bind(holds_directory(&self.rights, invocation).await?)
            .bind(user)
            .fetch_optional(&mut *connection)
            .await?;
        let mut candidates = candidates.ok_or(Error::NotFound)?;
        let has_more = candidates.len() > asked.limit;
        candidates.truncate(asked.limit);
        let next = candidates.last().filter(|_| has_more).map(i64::to_string);
        let people = people_on(connection, &invocation.tenant, &resource, &candidates, None)
            .await?
            .iter()
            .map(|person| person.actions(&rules, &resource, &declared))
            .filter(|found| match asked.action {
                Some(action) => found.actions.iter().any(|held| held == action),
                None => !found.actions.is_empty(),
            })
            .collect();
        Ok(PeoplePage { people, next })
    }
}
