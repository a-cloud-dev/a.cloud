mod notes;
mod preferences;
mod waiting;

use std::collections::BTreeMap;
use std::time::Duration;

use acloud_base::{Ask, Ctx, Db};
use acloud_files::{Entry, Of, View, list};
use sqlx::PgPool;

use crate::iam::Iam;
use crate::identity::Notices;
use crate::secret::unix_now;

pub use waiting::Waiting;

const PART_TIMEOUT: Duration = Duration::from_millis(200);
const RECENT_FILES: u16 = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdminNote {
    pub kind: String,
    pub details: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug)]
pub struct Reader {
    pub id: i64,
    pub is_admin: bool,
}

#[derive(Debug, Default)]
pub struct HomeParts {
    pub waiting: Option<Vec<Waiting>>,
    pub recent: Option<Vec<Entry>>,
    pub notes: Option<Vec<AdminNote>>,
}

#[derive(Clone)]
pub struct Home {
    db: PgPool,
    base: Db,
    iam: Iam,
    notices: Notices,
    patience: Duration,
}

async fn within<T>(patience: Duration, part: impl Future<Output = crate::Result<T>>) -> Option<T> {
    match tokio::time::timeout(patience, part).await {
        Ok(Ok(found)) => Some(found),
        Ok(Err(error)) => {
            tracing::warn!(%error, "a part of the start page failed");
            None
        }
        Err(_) => {
            tracing::warn!("a part of the start page took too long");
            None
        }
    }
}

impl Home {
    pub(crate) const fn new(db: PgPool, base: Db, iam: Iam, notices: Notices) -> Self {
        Self {
            db,
            base,
            iam,
            notices,
            patience: PART_TIMEOUT,
        }
    }

    #[must_use]
    pub fn with_patience(self, patience: Duration) -> Self {
        Self { patience, ..self }
    }

    pub async fn read(&self, reader: Reader) -> HomeParts {
        self.read_at(reader, unix_now()).await
    }

    pub async fn read_at(&self, reader: Reader, now: i64) -> HomeParts {
        let (waiting, recent, notes) = tokio::join!(
            within(self.patience, self.waiting(reader, now)),
            within(self.patience, self.recent(reader.id)),
            self.admin_notes(reader, now),
        );

        HomeParts {
            waiting,
            recent,
            notes,
        }
    }

    async fn recent(&self, person: i64) -> crate::Result<Vec<Entry>> {
        let mut c = self.base.connection().await?;
        let ctx = Ctx::person(person, &self.iam);
        let (view, ask) = (View::default(), Ask::first(RECENT_FILES));
        Ok(list(&mut c, &ctx, Of::Recent, &view, &ask).await?.items)
    }

    async fn admin_notes(&self, reader: Reader, now: i64) -> Option<Vec<AdminNote>> {
        if !reader.is_admin {
            return None;
        }

        within(self.patience, self.notes(now)).await
    }

    pub async fn start_page(&self, user_id: i64) -> crate::Result<String> {
        Ok(
            sqlx::query_scalar("SELECT start_page FROM users WHERE id = $1")
                .bind(user_id)
                .fetch_one(&self.db)
                .await?,
        )
    }

    pub async fn set_start_page(&self, user_id: i64, page: &str) -> crate::Result<()> {
        if !["home", "files"].contains(&page) {
            return Err(crate::Error::invalid("page", "unknown start page"));
        }
        sqlx::query("UPDATE users SET start_page = $2 WHERE id = $1")
            .bind(user_id)
            .bind(page)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}
