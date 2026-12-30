use super::Rights;
use super::decide::{Actor, Given, Question, Verdict, Who};
use super::snapshot::Snapshot;
use crate::{Call, Error, Principal, Result};

const HTTP: &str = "http";
const EVERYWHERE: &str = "";
pub const FREE_INTERFACES: [&str; 6] = [
    "acloud:platform/farewells",
    "acloud:platform/log",
    "acloud:platform/package-files",
    "acloud:platform/types",
    "acloud:platform/transactions",
    "acloud:platform/peers",
];

impl Rights {
    pub async fn require(&self, by: &Call, interface: &str) -> Result<()> {
        let capability = interface.split('@').next().unwrap_or(interface);
        let is_free = FREE_INTERFACES.contains(&capability);
        let given = (!is_free).then_some(Given {
            capability,
            resource: EVERYWHERE,
        });
        self.require_given(by, given).await
    }

    pub async fn require_host(&self, by: &Call, host: &str) -> Result<()> {
        let given = Given {
            capability: HTTP,
            resource: host,
        };
        self.require_given(by, Some(given)).await
    }

    async fn require_given(&self, by: &Call, given: Option<Given<'_>>) -> Result<()> {
        let actor = Actor {
            scope: &by.scope,
            generation: by.generation,
            who: match &by.principal {
                Principal::User(user) => Who::Person(Some(*user)),
                Principal::Service(name) => Who::Service(name),
            },
            zone: "",
        };
        let question = Question::Use {
            plugin: &by.plugin,
            digest: &by.digest,
            given,
        };
        let verdict = self.ask(&actor, question).await.map_err(unavailable)?;
        allowed(verdict).map(drop)
    }

    pub async fn person(&self, by: &Call) -> Result<i64> {
        let Principal::User(user) = by.principal else {
            return Err(Error::Denied);
        };
        if let Some(verdict) = self
            .shown
            .answer(|snapshot| snapshot.accounts.verdict(user))
        {
            return allowed(verdict);
        }
        let is_known = |found: &Snapshot| found.accounts.verdict(user).is_some();
        let newest = self.newest(is_known).await.map_err(unavailable)?;
        let verdict = newest.accounts.verdict(user);
        verdict.map_or(Err(Error::Denied), allowed)
    }

    pub async fn asking(&self, by: &Call) -> Result<Option<i64>> {
        match &by.principal {
            Principal::Service(plugin) if *plugin == by.plugin => Ok(None),
            _ => self.person(by).await.map(Some),
        }
    }
}

fn unavailable(error: acloud_base::Error) -> Error {
    tracing::error!(%error, "the rights of an app could not be looked up");
    Error::Unavailable
}

fn allowed<T>(verdict: Verdict<T>) -> Result<T> {
    match verdict {
        Verdict::Allowed(found) => Ok(found),
        Verdict::Refused(_) | Verdict::Unavailable(_) => Err(Error::Denied),
    }
}
