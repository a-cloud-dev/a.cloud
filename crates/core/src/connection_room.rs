use crate::error::Result;
use crate::servers::{COUNTED_SECONDS, Together, connections_of_others};
use crate::{Cloud, OWNER_CONNECTIONS};
use acloud_store::Limits;
use sqlx::{Connection, PgConnection};
use std::time::{Duration, Instant};

const LISTENERS: u32 = 2;
const SIGN_OF_LIFE: u32 = 1;
const MIGRATOR: u32 = 1;
const LOCK_OF_A_MIGRATION: u32 = 1;
const LOCKS_OF_THE_SWEEP: u32 = 2;
const FEWEST_REQUESTS: u32 = 4;
const LOOK_AGAIN: Duration = Duration::from_secs(1);
const ACCEPTED: &str = "SELECT current_setting('max_connections')::int4
    - current_setting('superuser_reserved_connections')::int4
    - coalesce(current_setting('reserved_connections', true), '0')::int4";

const REPORTED: &str = "SELECT pool, connections FROM cloud_servers
    WHERE abs(seen_at - extract(epoch FROM now())) < $1";

pub fn most_connections(requests: u32, sessions: u32) -> usize {
    let pools = requests + sessions + OWNER_CONNECTIONS;
    let single = LISTENERS + SIGN_OF_LIFE + MIGRATOR + LOCK_OF_A_MIGRATION + LOCKS_OF_THE_SWEEP;
    (pools + single) as usize + Limits::default().max_open
}

pub(crate) async fn accepted(c: &mut PgConnection) -> Result<usize> {
    let accepted: i32 = sqlx::query_scalar(ACCEPTED).fetch_one(c).await?;
    Ok(usize::try_from(accepted).unwrap_or(0))
}

pub(crate) fn least_connections() -> usize {
    most_connections(FEWEST_REQUESTS, FEWEST_REQUESTS)
}

fn fitting(free: usize, requests: u32, sessions: u32) -> u32 {
    let lacking = most_connections(requests, sessions).saturating_sub(free);
    let fitting = requests.saturating_sub(u32::try_from(lacking).unwrap_or(u32::MAX));
    fitting.max(FEWEST_REQUESTS.min(requests))
}

pub async fn request_connections(
    database_url: &str,
    (requests, sessions): (u32, u32),
    patience: Duration,
) -> Result<u32> {
    let mut c = PgConnection::connect(database_url).await?;
    let until = Instant::now() + patience;
    loop {
        let open = connections_of_others(&mut c).await?;
        let free = accepted(&mut c).await?.saturating_sub(open);
        let fitting = fitting(free, requests, sessions);
        if fitting == requests || open == 0 || Instant::now() >= until {
            c.close().await?;
            return Ok(fitting);
        }
        tokio::time::sleep(LOOK_AGAIN).await;
    }
}

pub(crate) fn too_many(together: Together) -> Option<String> {
    let Together {
        servers,
        connections,
        accepted,
    } = together;
    (connections > accepted).then(|| {
        format!(
            "PostgreSQL accepts {accepted} connections, but the {servers} servers of this cloud \
             together open up to {connections}, so this one was not started: raise max_connections \
             of PostgreSQL (PG_MAX_CONNECTIONS) or lower DB_MAX_CONNECTIONS on every server"
        )
    })
}

impl Cloud {
    pub async fn accepted_connections(&self) -> Result<usize> {
        accepted(&mut *self.db.acquire().await?).await
    }

    pub async fn connections_of_pools(&self) -> Result<Vec<(String, usize)>> {
        let reported: Vec<(String, i32)> = sqlx::query_as(REPORTED)
            .bind(COUNTED_SECONDS)
            .fetch_all(&mut *self.db.acquire().await?)
            .await?;
        let reported = reported.into_iter();
        Ok(reported
            .map(|(pool, open)| (pool, usize::try_from(open).unwrap_or(0)))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_takes_what_the_others_leave() {
        let usual = most_connections(12, 4);
        assert_eq!(fitting(usual, 12, 4), 12);
        assert_eq!(fitting(usual - 5, 12, 4), 7);
        assert_eq!(fitting(0, 12, 4), 4);
        assert_eq!(fitting(0, 2, 4), 2);
    }

    #[test]
    fn a_server_that_no_longer_fits_says_what_to_change() {
        let together = |connections| Together {
            servers: 4,
            connections,
            accepted: 97,
        };
        assert_eq!(too_many(together(97)), None);
        let reason = too_many(together(128)).unwrap();
        for part in [
            "97",
            "128",
            "4 servers",
            "PG_MAX_CONNECTIONS",
            "DB_MAX_CONNECTIONS",
        ] {
            assert!(reason.contains(part), "{reason}");
        }
    }
}
