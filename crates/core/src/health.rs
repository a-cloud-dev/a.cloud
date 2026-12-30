use std::path::Path;
use std::time::{Duration, Instant};

pub use acloud_files::disk_space;
use acloud_search::{Backlog, backlog};

use crate::Cloud;
use crate::connection_room::least_connections;
use crate::secret::unix_now;

const PROBE_TIMEOUT: Duration = Duration::from_secs(3);
const SLOW_QUERY: Duration = Duration::from_millis(250);
const GIB: u64 = 1024 * 1024 * 1024;
const MIB: u64 = 1024 * 1024;
const OUTBOX_LONG: i64 = 1000;
const QUEUE_OLD_SECONDS: i64 = 3600;
const QUEUE_STUCK_SECONDS: i64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub id: &'static str,
    pub status: Status,
    pub facts: Vec<(&'static str, String)>,
}

impl Check {
    pub fn new(id: &'static str, status: Status, facts: Vec<(&'static str, String)>) -> Self {
        Self { id, status, facts }
    }
}

pub async fn checks(cloud: &Cloud, data_dir: &Path) -> Vec<Check> {
    vec![
        database(cloud).await,
        blob_store(data_dir).await,
        search_outbox(cloud).await,
        outgoing(cloud).await,
        servers(cloud).await,
    ]
}

pub async fn plugin_storage(cloud: &Cloud) -> Check {
    let found: Result<(String, bool), _> =
        sqlx::query_as("SELECT rolname::text, rolsuper FROM pg_roles WHERE rolname = current_user")
            .fetch_one(&cloud.owner)
            .await;
    match found {
        Ok((login, is_administrator)) => {
            let status = if is_administrator {
                Status::Ok
            } else {
                Status::Error
            };
            Check::new("pluginStorage", status, vec![("login", login)])
        }
        Err(error) => Check::new(
            "pluginStorage",
            Status::Error,
            vec![("error", error.to_string())],
        ),
    }
}

async fn servers(cloud: &Cloud) -> Check {
    match cloud.servers.together().await {
        Ok(together) => {
            let room = together.accepted.saturating_sub(together.connections);
            let status = if together.servers > 1 && room < least_connections() {
                Status::Warning
            } else {
                Status::Ok
            };
            let facts = vec![
                ("servers", together.servers.to_string()),
                ("open", together.connections.to_string()),
                ("accepted", together.accepted.to_string()),
            ];
            Check::new("servers", status, facts)
        }
        Err(error) => Check::new("servers", Status::Error, vec![("error", error.to_string())]),
    }
}

async fn database(cloud: &Cloud) -> Check {
    let started = Instant::now();
    let reached =
        tokio::time::timeout(PROBE_TIMEOUT, sqlx::query("SELECT 1").execute(&cloud.db)).await;
    let latency = started.elapsed();
    let millis = latency.as_millis().to_string();
    match reached {
        Ok(Ok(_)) => {
            let applied: i64 =
                sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations WHERE success")
                    .fetch_one(&cloud.db)
                    .await
                    .unwrap_or(0);
            let expected = i64::try_from(sqlx::migrate!().migrations.len()).unwrap_or(i64::MAX);
            let behind = applied < expected;
            let status = if behind {
                Status::Error
            } else if latency > SLOW_QUERY {
                Status::Warning
            } else {
                Status::Ok
            };
            Check::new(
                "database",
                status,
                vec![
                    ("latencyMs", millis),
                    ("migrationsApplied", applied.to_string()),
                    ("migrationsExpected", expected.to_string()),
                ],
            )
        }
        Ok(Err(error)) => Check::new(
            "database",
            Status::Error,
            vec![("error", error.to_string())],
        ),
        Err(_) => Check::new(
            "database",
            Status::Error,
            vec![("error", "timeout".to_owned())],
        ),
    }
}

async fn blob_store(data_dir: &Path) -> Check {
    let directory = data_dir.to_path_buf();
    let probed = tokio::time::timeout(
        PROBE_TIMEOUT,
        tokio::task::spawn_blocking(move || probe_directory(&directory)),
    )
    .await;
    match probed {
        Ok(Ok(Ok((free, total)))) => {
            let status = space_status(free, total);
            let used = (total - free.min(total))
                .saturating_mul(100)
                .checked_div(total)
                .unwrap_or(0);
            Check::new(
                "blobs",
                status,
                vec![
                    ("freeBytes", free.to_string()),
                    ("totalBytes", total.to_string()),
                    ("usedPercent", used.to_string()),
                ],
            )
        }
        Ok(Ok(Err(error))) => {
            Check::new("blobs", Status::Error, vec![("error", error.to_string())])
        }
        _ => Check::new(
            "blobs",
            Status::Error,
            vec![("error", "timeout".to_owned())],
        ),
    }
}

fn space_status(free: u64, total: u64) -> Status {
    let share = free.saturating_mul(100).checked_div(total).unwrap_or(100);
    if free < 100 * MIB || share < 1 {
        Status::Error
    } else if free < GIB || share < 5 {
        Status::Warning
    } else {
        Status::Ok
    }
}

fn probe_directory(directory: &Path) -> std::io::Result<(u64, u64)> {
    let probe = directory.join(format!(".health-{}", std::process::id()));
    std::fs::write(&probe, b"ok")?;
    std::fs::remove_file(&probe)?;
    disk_space(directory)
}

async fn waiting(cloud: &Cloud) -> crate::Result<Backlog> {
    backlog(&mut *cloud.base.connection().await?).await
}

async fn search_outbox(cloud: &Cloud) -> Check {
    match waiting(cloud).await {
        Ok(backlog) => {
            let status = if backlog.dead > 0 || backlog.pending > OUTBOX_LONG {
                Status::Warning
            } else {
                Status::Ok
            };
            Check::new(
                "search",
                status,
                vec![
                    ("pending", backlog.pending.to_string()),
                    ("claimed", backlog.claimed.to_string()),
                    ("dead", backlog.dead.to_string()),
                ],
            )
        }
        Err(error) => Check::new("search", Status::Error, vec![("error", error.to_string())]),
    }
}

async fn outgoing(cloud: &Cloud) -> Check {
    let found: Result<(i64, Option<i64>), sqlx::Error> = sqlx::query_as(
        "SELECT count(*), min(send_at) FROM outgoing_messages WHERE state IN ('waiting', 'sending') AND send_at <= extract(epoch FROM now())",
    )
    .fetch_one(&cloud.db)
    .await;
    match found {
        Ok((depth, oldest)) => {
            let age = oldest.map_or(0, |created| (unix_now() - created).max(0));
            let status = if age > QUEUE_STUCK_SECONDS {
                Status::Error
            } else if age > QUEUE_OLD_SECONDS {
                Status::Warning
            } else {
                Status::Ok
            };
            Check::new(
                "outgoing",
                status,
                vec![
                    ("depth", depth.to_string()),
                    ("oldestSeconds", age.to_string()),
                ],
            )
        }
        Err(error) => Check::new(
            "outgoing",
            Status::Error,
            vec![("error", error.to_string())],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_space_is_graded_by_size_and_share() {
        assert_eq!(space_status(50 * GIB, 100 * GIB), Status::Ok);
        assert_eq!(space_status(GIB / 2, 10 * GIB), Status::Warning);
        assert_eq!(space_status(GIB / 2, 100 * GIB), Status::Error);
        assert_eq!(space_status(4 * GIB, 100 * GIB), Status::Warning);
        assert_eq!(space_status(50 * MIB, 100 * GIB), Status::Error);
        assert_eq!(space_status(0, 0), Status::Error);
    }
}
