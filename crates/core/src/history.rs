use sqlx::PgConnection;
use sqlx::migrate::Migrator;

use crate::{Error, Result};

const EARLIER: &str = "this database belongs to an earlier version of a.cloud, so it was not started \
     and nothing in it was changed: set up a new a.cloud with an empty database, see docs/install.md";

const NEWER: &str = "SELECT version, description FROM _sqlx_migrations
    WHERE version <> ALL($1) ORDER BY version";
const BEARS: &str = " bears ";

type Release = [u64; 3];

async fn has_history(database: &mut PgConnection) -> Result<bool> {
    Ok(
        sqlx::query_scalar("SELECT to_regclass('_sqlx_migrations') IS NOT NULL")
            .fetch_one(database)
            .await?,
    )
}

pub(crate) async fn refuse_earlier(database: &mut PgConnection, ours: &Migrator) -> Result<()> {
    if !has_history(database).await? {
        return Ok(());
    }
    let first: Option<(i64, Vec<u8>)> =
        sqlx::query_as("SELECT version, checksum FROM _sqlx_migrations ORDER BY version LIMIT 1")
            .fetch_optional(database)
            .await?;
    let is_ours = first.is_none_or(|(version, checksum)| {
        ours.iter()
            .any(|one| one.version == version && *one.checksum == *checksum)
    });
    if is_ours {
        return Ok(());
    }
    Err(Error::invalid("database", EARLIER))
}

pub(crate) async fn refuse_unbearable(database: &mut PgConnection, ours: &Migrator) -> Result<()> {
    if !has_history(database).await? {
        return Ok(());
    }
    let known: Vec<i64> = ours.iter().map(|one| one.version).collect();
    let newer: Vec<(i64, String)> = sqlx::query_as(NEWER)
        .bind(known)
        .fetch_all(database)
        .await?;
    let own = release(env!("CARGO_PKG_VERSION"), '.');
    let unbearable = newer
        .iter()
        .find(|(_, name)| !own.is_some_and(|own| is_borne_by(name, own)));
    match unbearable {
        None => Ok(()),
        Some((version, _)) => Err(Error::invalid("database", needs_the_newer(*version))),
    }
}

fn needs_the_newer(version: i64) -> String {
    format!(
        "a newer version of a.cloud has changed this database (step {version}), and a.cloud {} cannot \
         work with it, so it was not started: start the newer version, or go back to the backup from \
         before the update",
        env!("CARGO_PKG_VERSION")
    )
}

fn is_borne_by(name: &str, own: Release) -> bool {
    name.rsplit_once(BEARS)
        .and_then(|(_, oldest)| release(oldest, ' '))
        .is_some_and(|oldest| oldest <= own)
}

fn release(text: &str, between: char) -> Option<Release> {
    let numbers: Option<Vec<u64>> = text
        .split(between)
        .map(|number| number.parse().ok())
        .collect();
    numbers?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST_THAT_SAYS_IT: i64 = 1520;
    const LAST_THAT_CANNOT_ASK: Release = [0, 8, 4];
    const ENDS_THE_EARLIER: &str = " needs all servers new";

    #[test]
    fn a_step_is_borne_from_the_release_it_names() {
        assert!(is_borne_by("one more table bears 0 8 4", [0, 8, 4]));
        assert!(is_borne_by("one more table bears 0 8 4", [0, 10, 0]));
        assert!(!is_borne_by("one more table bears 0 8 4", [0, 8, 3]));
        assert!(!is_borne_by("a table is gone", [0, 8, 4]));
        assert!(!is_borne_by("a bear bears cubs", [0, 8, 4]));
    }

    #[test]
    fn every_new_step_says_whether_earlier_servers_can_go_on_beside_it() {
        for one in sqlx::migrate!()
            .iter()
            .filter(|one| one.version >= FIRST_THAT_SAYS_IT)
        {
            let name = &one.description;
            let names_a_release = name
                .rsplit_once(BEARS)
                .and_then(|(_, oldest)| release(oldest, ' '))
                .is_some_and(|oldest| oldest > LAST_THAT_CANNOT_ASK);

            assert!(
                names_a_release || name.ends_with(ENDS_THE_EARLIER),
                "{} {name}: end the file name with _bears_ and the oldest release that can work with \
                 it, later than 0.8.4, which starts on no newer database, or with \
                 _needs_all_servers_new",
                one.version
            );
        }
    }
}
