mod events;
mod notes;
mod preferences;
mod waiting;

use std::collections::BTreeMap;
use std::time::Duration;

use sqlx::PgPool;

use crate::calendar::Calendars;
use crate::files::{Entry, Files};
use crate::identity::Notices;
use crate::secret::unix_now;
use crate::users::Users;
use crate::wiki::{RecentPage, Wiki};

pub use events::{DayName, HomeEvent, HomeEvents};
pub use waiting::Waiting;

const PART_TIMEOUT: Duration = Duration::from_millis(200);
const RECENT_FILES: i64 = 8;
const RECENT_WIKI_PAGES: i64 = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdminNote {
    pub kind: String,
    pub details: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug)]
pub struct Reader<'a> {
    pub id: i64,
    pub is_admin: bool,
    pub time_zone: Option<&'a str>,
}

#[derive(Debug, Default)]
pub struct HomeParts {
    pub events: Option<HomeEvents>,
    pub waiting: Option<Vec<Waiting>>,
    pub recent: Option<Vec<Entry>>,
    pub wiki: Option<Vec<RecentPage>>,
    pub notes: Option<Vec<AdminNote>>,
}

#[derive(Clone)]
pub struct Home {
    db: PgPool,
    files: Files,
    calendars: Calendars,
    notices: Notices,
    wiki: Wiki,
    users: Users,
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
    pub(crate) const fn new(
        db: PgPool,
        files: Files,
        calendars: Calendars,
        notices: Notices,
        wiki: Wiki,
        users: Users,
    ) -> Self {
        Self {
            db,
            files,
            calendars,
            notices,
            wiki,
            users,
            patience: PART_TIMEOUT,
        }
    }

    #[must_use]
    pub fn with_patience(self, patience: Duration) -> Self {
        Self { patience, ..self }
    }

    pub async fn read(&self, reader: Reader<'_>) -> HomeParts {
        self.read_at(reader, unix_now()).await
    }

    pub async fn read_at(&self, reader: Reader<'_>, now: i64) -> HomeParts {
        let (events, waiting, recent, wiki, notes) = tokio::join!(
            within(self.patience, self.events(reader, now)),
            within(self.patience, self.waiting(reader, now)),
            within(self.patience, self.files.recent(reader.id, RECENT_FILES)),
            within(
                self.patience,
                self.wiki.recently_updated(reader.id, RECENT_WIKI_PAGES)
            ),
            self.admin_notes(reader, now),
        );

        HomeParts {
            events,
            waiting,
            recent,
            wiki,
            notes,
        }
    }

    async fn admin_notes(&self, reader: Reader<'_>, now: i64) -> Option<Vec<AdminNote>> {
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
        self.users.invalidate();

        Ok(())
    }
}
