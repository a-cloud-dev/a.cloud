use sqlx::PgConnection;

use super::Resources;
use crate::lens::{Shows, active_kinds, declared_kinds};
use crate::{Call, Error, Result};

const MAX_ACTIONS: usize = 16;

pub(super) struct Declared {
    actions: Vec<String>,
    sees: Option<String>,
}

impl Declared {
    pub(super) fn actions(&self) -> &[String] {
        &self.actions
    }

    pub(super) fn sees(&self) -> Option<&str> {
        self.sees.as_deref()
    }

    pub(super) fn shows(&self) -> Shows<'_> {
        (&self.actions, self.sees())
    }

    pub(super) fn require_known(&self, action: &str) -> Result<()> {
        if self.actions.iter().any(|known| known == action) {
            Ok(())
        } else {
            Err(Error::Invalid(
                "an action that the plugin declares for this kind".into(),
            ))
        }
    }

    pub(super) fn require(&self, kind: &str, actions: &[String]) -> Result<()> {
        let is_known = |action: &String| self.actions.contains(action);
        if !(1..=MAX_ACTIONS).contains(&actions.len()) || !actions.iter().all(is_known) {
            return Err(Error::Invalid(
                "1 to 16 actions that the plugin declares for this kind".into(),
            ));
        }
        match self.sees() {
            Some(sees) if !actions.iter().any(|action| action == sees) => {
                Err(Error::Invalid(format!(
                    "`{}` without `{sees}` on kind `{kind}` gives nothing: share `{sees}` too",
                    actions.join("`, `")
                )))
            }
            _ => Ok(()),
        }
    }
}

pub(super) async fn declared_on(
    conn: &mut PgConnection,
    invocation: &Call,
    kind: &str,
) -> Result<Declared> {
    declared_kinds(conn, &invocation.plugin, &invocation.digest)
        .await?
        .into_iter()
        .find(|found| found.kind == kind)
        .map(|found| Declared {
            actions: found.actions,
            sees: found.sees,
        })
        .ok_or_else(|| Error::Invalid("the plugin does not declare this resource kind".into()))
}

impl Resources {
    pub(super) async fn declared_by(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        owner: &str,
        kind: &str,
    ) -> Result<Declared> {
        if owner == invocation.plugin {
            return self.declared(connection, invocation, kind).await;
        }
        active_kinds(&mut *connection)
            .await
            .map_err(|_| Error::Unavailable)?
            .into_iter()
            .find(|found| found.plugin == owner && found.kind == kind)
            .map(|found| Declared {
                actions: found.actions,
                sees: found.sees,
            })
            .ok_or_else(|| Error::Invalid("that plugin does not declare this resource kind".into()))
    }

    pub(super) async fn declared(
        &self,
        connection: &mut PgConnection,
        invocation: &Call,
        kind: &str,
    ) -> Result<Declared> {
        declared_on(connection, invocation, kind).await
    }
}
