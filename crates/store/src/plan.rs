use crate::{Error, Result, gate};

const MAX_MIGRATIONS: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migration {
    pub number: i64,
    pub name: String,
    pub statements: String,
}

impl Migration {
    pub(crate) fn checksum(&self) -> String {
        blake3::hash(self.statements.as_bytes())
            .to_hex()
            .to_string()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Plan<'a> {
    pub(crate) migrations: &'a [Migration],
    pub(crate) compatible_from: Option<i64>,
}

impl<'a> Plan<'a> {
    pub fn new(migrations: &'a [Migration], compatible_from: Option<i64>) -> Result<Self> {
        check_migrations(migrations)?;
        Ok(Self {
            migrations,
            compatible_from,
        })
    }
}

fn check_migrations(migrations: &[Migration]) -> Result<()> {
    let is_ordered = migrations
        .windows(2)
        .all(|two| two[0].number < two[1].number);
    if migrations.len() > MAX_MIGRATIONS
        || !is_ordered
        || migrations.iter().any(|migration| migration.number < 1)
    {
        return Err(Error::Invalid(
            "migrations are numbered upwards from 1".into(),
        ));
    }
    for migration in migrations {
        gate::migration(&migration.statements)?;
    }
    Ok(())
}
