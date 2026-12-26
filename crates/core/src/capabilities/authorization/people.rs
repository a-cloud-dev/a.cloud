use super::Resources;
use super::others::{Person, one_sees};
use super::{check_reference, owned, unavailable};
use crate::capabilities::identity::asking;
use crate::capabilities::{CapabilityError, CapabilityResult, Invocation};
use crate::iam::plugin::PluginRules;

pub const MAX_PEOPLE: usize = 200;

const CANDIDATES: &str = include_str!("../../../sql/plugins/people_candidates.sql");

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
    fn checked(&self) -> CapabilityResult<i64> {
        check_reference(self.kind, self.id)?;
        if !(1..=MAX_PEOPLE).contains(&self.limit) {
            return Err(CapabilityError::Limit(format!(
                "a page holds 1 to {MAX_PEOPLE} people"
            )));
        }
        self.after.map_or(Ok(0), |after| {
            after
                .parse()
                .map_err(|_| CapabilityError::Invalid("the page starts after a person".into()))
        })
    }
}

impl Resources {
    pub async fn people_of(
        &self,
        invocation: &Invocation,
        asked: PeopleAsked<'_>,
    ) -> CapabilityResult<PeoplePage> {
        let after = asked.checked()?;
        let user = asking(&mut *self.db.acquire().await?, invocation).await?;
        let declared = self.declared(invocation, asked.kind).await?;
        if let Some(action) = asked.action {
            declared.require_known(action)?;
        }
        let resource = owned(invocation, asked.kind, asked.id);
        let rules = PluginRules::load(&self.db).await.map_err(unavailable)?;
        let caller: Vec<Person> = self
            .people_on(&invocation.tenant, &resource, &[], user)
            .await?;
        if user.is_some() && !one_sees(&caller, &rules, &resource, &declared) {
            return Err(CapabilityError::NotFound);
        }
        let one_more = i64::try_from(asked.limit + 1).unwrap_or(i64::MAX);
        let candidates: Option<Vec<i64>> = sqlx::query_scalar(CANDIDATES)
            .bind(&invocation.tenant)
            .bind(&resource.owner)
            .bind(&resource.kind)
            .bind(&resource.id)
            .bind(after)
            .bind(one_more)
            .fetch_optional(&self.db)
            .await?;
        let mut candidates = candidates.ok_or(CapabilityError::NotFound)?;
        let has_more = candidates.len() > asked.limit;
        candidates.truncate(asked.limit);
        let next = candidates.last().filter(|_| has_more).map(i64::to_string);
        let people = self
            .people_on(&invocation.tenant, &resource, &candidates, None)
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
