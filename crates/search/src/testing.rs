use acloud_base::{Db, Result};

use crate::operators::parse;
use crate::{Report, Search, outbox};

const GIVE_UP: &str = "UPDATE search_outbox SET attempts = $1, last_error = $2";

const DUE_NOW: &str = "UPDATE search_outbox SET run_after = 0";
const ROUNDS: usize = 2;

pub fn plain_text(query: &str, now: i64) -> String {
    parse(query, now).text
}

pub async fn claim(db: &Db, worker: &str, limit: i64) -> Result<Vec<outbox::Job>> {
    let mut c = db.connection().await?;
    outbox::claim(&mut c, worker, outbox::Lane::Fast, limit).await
}

pub async fn give_up(db: &Db, reason: &str) -> Result<()> {
    sqlx::query(GIVE_UP)
        .bind(outbox::MAX_ATTEMPTS)
        .bind(reason)
        .execute(&mut *db.connection().await?)
        .await?;
    Ok(())
}

pub async fn fail(db: &Db, job: &outbox::Job, error: &str) -> Result<()> {
    let mut tx = db.begin();
    outbox::fail(&mut tx, job, error).await?;
    tx.commit().await
}

impl Search {
    pub async fn index_now(&self) -> Result<Report> {
        let mut failed = 0;
        let mut last = Report::default();
        for _ in 0..ROUNDS {
            sqlx::query(DUE_NOW)
                .execute(&mut *self.db.connection().await?)
                .await?;
            last = self.work_until_idle("test").await?;
            failed += last.failed;
        }
        Ok(Report { failed, ..last })
    }
}
