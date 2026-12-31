use acloud_people::gone::{self, Standing};
use sqlx::PgConnection;

use crate::resources::Grantee;
use crate::{Call, Error, Principal, Result, Rights};

macro_rules! known_to_the_app {
    ($tenant:literal, $plugin:literal) => {
        concat!(
            "(EXISTS (SELECT 1 FROM plugin_resources
                WHERE owner_id = users.id AND tenant = ",
            $tenant,
            " AND plugin_id = ",
            $plugin,
            ")
            OR EXISTS (SELECT 1 FROM plugin_resource_shares
                WHERE tenant = ",
            $tenant,
            " AND plugin_id = ",
            $plugin,
            " AND (user_id = users.id
                    OR group_id IN (SELECT group_id FROM group_members WHERE user_id = users.id)))
            OR EXISTS (SELECT 1 FROM plugin_file_grants
                WHERE tenant = ",
            $tenant,
            " AND plugin_id = ",
            $plugin,
            " AND person_id = users.id)
            OR EXISTS (SELECT 1 FROM plugin_kind_grants
                WHERE tenant = ",
            $tenant,
            " AND plugin_id = ",
            $plugin,
            " AND person_id = users.id AND given_at IS NOT NULL)
            OR EXISTS (SELECT 1 FROM plugin_people
                WHERE tenant = ",
            $tenant,
            " AND plugin_id = ",
            $plugin,
            " AND person_id = users.id))"
        )
    };
}
pub(crate) use known_to_the_app;
const KNOWN_TO_THE_APP: &str = concat!(
    "SELECT id FROM users WHERE id = ANY($1) AND ",
    known_to_the_app!("$2", "$3")
);
const NAMED: &str = concat!(
    "SELECT id, display_name FROM users
    WHERE id = ANY($1) AND NOT is_disabled AND ($4 OR id = $5 OR ",
    known_to_the_app!("$2", "$3"),
    ") ORDER BY id"
);
const MET: &str = "WITH met AS (
        INSERT INTO plugin_people (tenant, plugin_id, person_id) VALUES ($2, $3, $1)
        ON CONFLICT DO NOTHING
    )
    SELECT username, display_name, time_zone, language FROM users
    WHERE id = $1 AND NOT is_disabled";
const MEET: &str = "INSERT INTO plugin_people (person_id, tenant, plugin_id)
    VALUES ($1, $2, $3) ON CONFLICT DO NOTHING";
const DIRECTORY: &str = "acloud:platform/directory";
const GROUP_SHARED_WITH: &str = "SELECT EXISTS (SELECT 1 FROM plugin_resource_shares
    WHERE tenant = $1 AND plugin_id = $2 AND group_id = $3)";
pub const MAX_LOOKUP: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorKind {
    User,
    Service,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    pub id: String,
    pub account: Option<String>,
    pub display_name: String,
    pub language: Option<String>,
    pub time_zone: Option<String>,
    pub kind: ActorKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub display_name: String,
}

pub(crate) async fn holds_directory(rights: &Rights, by: &Call) -> Result<bool> {
    match rights.require(by, DIRECTORY).await {
        Ok(()) => Ok(true),
        Err(Error::Denied) => Ok(false),
        Err(error) => Err(error),
    }
}

pub(crate) async fn met(
    c: &mut PgConnection,
    (tenant, plugin): (&str, &str),
    grantee: Grantee,
) -> std::result::Result<(), sqlx::Error> {
    let Grantee::User(person) = grantee else {
        return Ok(());
    };
    sqlx::query(MEET)
        .bind(person)
        .bind(tenant)
        .bind(plugin)
        .execute(c)
        .await?;
    Ok(())
}

pub(crate) async fn speakable(
    rights: &Rights,
    connection: &mut PgConnection,
    by: &Call,
    caller: Option<i64>,
    ids: Vec<i64>,
) -> Result<Vec<i64>> {
    if holds_directory(rights, by).await? {
        return Ok(ids);
    }
    let known: Vec<i64> = sqlx::query_scalar(KNOWN_TO_THE_APP)
        .bind(&ids)
        .bind(&by.tenant)
        .bind(&by.plugin)
        .fetch_all(connection)
        .await?;
    Ok(ids
        .into_iter()
        .filter(|id| Some(*id) == caller || known.contains(id))
        .collect())
}

#[derive(Clone, Copy)]
pub struct Naming {
    pub(crate) person: i64,
    pub(crate) has_directory: bool,
}

impl Naming {
    pub(crate) async fn of(rights: &Rights, by: &Call, person: i64) -> Result<Self> {
        Ok(Self {
            person,
            has_directory: holds_directory(rights, by).await?,
        })
    }

    pub(crate) async fn knows(
        self,
        c: &mut PgConnection,
        by: &Call,
        grantee: Grantee,
    ) -> Result<bool> {
        if self.has_directory {
            return Ok(true);
        }
        match grantee {
            Grantee::Everyone => Ok(true),
            Grantee::User(id) if id == self.person => Ok(true),
            Grantee::User(id) => Ok(sqlx::query_scalar::<_, i64>(KNOWN_TO_THE_APP)
                .bind([id])
                .bind(&by.tenant)
                .bind(&by.plugin)
                .fetch_optional(c)
                .await?
                .is_some()),
            Grantee::Group(id) => Ok(sqlx::query_scalar(GROUP_SHARED_WITH)
                .bind(&by.tenant)
                .bind(&by.plugin)
                .bind(id)
                .fetch_one(c)
                .await?),
        }
    }
}

pub async fn actor(rights: &Rights, by: &Call, named: &mut Option<Actor>) -> Result<Actor> {
    let user = match &by.principal {
        Principal::Service(name) => return Ok(service(name)),
        Principal::User(_) => rights.person(by).await?,
    };
    if let Some(actor) = named {
        return Ok(actor.clone());
    }
    let mut c = rights.db().acquire().await?;
    let actor = read(&mut c, by, user).await?.ok_or(Error::Denied)?;
    *named = Some(actor.clone());
    Ok(actor)
}

fn service(name: &str) -> Actor {
    Actor {
        id: name.to_owned(),
        account: None,
        display_name: name.to_owned(),
        language: None,
        time_zone: None,
        kind: ActorKind::Service,
    }
}

async fn read(c: &mut PgConnection, by: &Call, user: i64) -> Result<Option<Actor>> {
    let found: Option<(String, String, String, String)> = sqlx::query_as(MET)
        .bind(user)
        .bind(&by.tenant)
        .bind(&by.plugin)
        .fetch_optional(c)
        .await?;
    Ok(
        found.map(|(account, display_name, time_zone, language)| Actor {
            id: user.to_string(),
            account: Some(account),
            display_name,
            language: Some(language).filter(|code| !code.is_empty()),
            time_zone: Some(time_zone).filter(|zone| !zone.is_empty()),
            kind: ActorKind::User,
        }),
    )
}

pub async fn standing_of(rights: &Rights, by: &Call, ids: &[String]) -> Result<Vec<Standing>> {
    if rights.asking(by).await?.is_some() {
        return Err(Error::Denied);
    }
    if ids.len() > MAX_LOOKUP {
        return Err(Error::Limit(format!(
            "at most {MAX_LOOKUP} people in one question"
        )));
    }
    let asked: Vec<Option<i64>> = ids.iter().map(|id| id.parse().ok()).collect();
    let mut connection = rights.db().acquire().await?;
    let known: Vec<i64> = sqlx::query_scalar(KNOWN_TO_THE_APP)
        .bind(&asked)
        .bind(&by.tenant)
        .bind(&by.plugin)
        .fetch_all(&mut *connection)
        .await?;
    let found = gone::standing_of(&mut connection, &asked).await?;
    let told = asked.iter().zip(found).map(|(id, standing)| {
        let is_known = id.is_some_and(|id| known.contains(&id));
        match standing {
            Standing::Active | Standing::Away if !is_known => Standing::Unknown,
            standing => standing,
        }
    });
    Ok(told.collect())
}

pub async fn people(rights: &Rights, by: &Call, ids: &[String]) -> Result<Vec<Person>> {
    let person = rights.person(by).await?;
    if ids.len() > MAX_LOOKUP {
        return Err(Error::Limit(format!(
            "at most {MAX_LOOKUP} people in one lookup"
        )));
    }
    let wanted: Vec<i64> = ids.iter().filter_map(|id| id.parse().ok()).collect();
    let naming = Naming::of(rights, by, person).await?;
    let found: Vec<(i64, String)> = sqlx::query_as(NAMED)
        .bind(wanted)
        .bind(&by.tenant)
        .bind(&by.plugin)
        .bind(naming.has_directory)
        .bind(person)
        .fetch_all(rights.db())
        .await?;
    Ok(found
        .into_iter()
        .map(|(id, display_name)| Person {
            id: id.to_string(),
            display_name,
        })
        .collect())
}
