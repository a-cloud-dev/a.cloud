use std::collections::HashMap;

use acloud_base::audit::{Event, Outcome, append};
use acloud_base::{Error, Result, settings};
use sqlx::{PgConnection, PgPool};

use crate::By;
use crate::identity::{Provider, SsoClaims, Told};
use crate::line::one_line;
use crate::users::User;

pub const OWN_POSITION: &str = "instance.own_position";
pub const MAX_POSITION: usize = 100;
pub const DELIVERED: &str = "delivered by single sign-on";
const TOO_LONG: &str = "use at most 100 characters";
const CHANGED: &str = "person.position";

const HELD: &str = "SELECT username, title, department, title_from, department_from FROM users
    WHERE id = $1 AND NOT is_team AND deleted_at IS NULL FOR UPDATE";
const WRITE: &str = "UPDATE users SET title = $2, department = $3 WHERE id = $1";
const DELIVER: &str = "UPDATE users
    SET title = $2, title_from = $3, department = $4, department_from = $5
    WHERE id = $1 RETURNING *";
const LET_GO: &str = "UPDATE users SET
        title_from = CASE WHEN $2 THEN NULLIF(title_from, $1) ELSE title_from END,
        department_from = CASE WHEN $3 THEN NULLIF(department_from, $1) ELSE department_from END
    WHERE (id = $4 OR $4 IS NULL)
        AND (($2 AND title_from = $1) OR ($3 AND department_from = $1))";
const VISIBLE: &str = "SELECT id, title_from IS NULL, department_from IS NULL FROM users
    WHERE id = ANY($1) AND NOT is_disabled AND NOT is_team AND deleted_at IS NULL";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PositionChange {
    pub title: Option<String>,
    pub department: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changeable {
    pub title: bool,
    pub department: bool,
}

impl Changeable {
    pub(crate) const ALL: Self = Self {
        title: true,
        department: true,
    };
}

#[derive(sqlx::FromRow)]
struct Held {
    username: String,
    title: String,
    department: String,
    title_from: Option<i64>,
    department_from: Option<i64>,
}

fn written(
    field: &'static str,
    held: &str,
    wanted: Option<&str>,
    from: Option<i64>,
) -> Result<String> {
    let Some(wanted) = wanted.map(one_line) else {
        return Ok(held.to_owned());
    };
    if wanted != held && from.is_some() {
        return Err(Error::invalid(field, DELIVERED));
    }
    if wanted.chars().count() > MAX_POSITION {
        return Err(Error::invalid(field, TOO_LONG));
    }
    Ok(wanted)
}

pub fn is_too_long(text: &str) -> bool {
    one_line(text).chars().count() > MAX_POSITION
}

async fn held(tx: &mut PgConnection, person: i64) -> Result<Held> {
    Ok(sqlx::query_as(HELD).bind(person).fetch_one(tx).await?)
}

pub(crate) async fn place(
    tx: &mut PgConnection,
    person: i64,
    change: &PositionChange,
) -> Result<()> {
    let before = held(&mut *tx, person).await?;
    write(tx, person, &before, change).await.map(drop)
}

async fn write(
    tx: &mut PgConnection,
    person: i64,
    before: &Held,
    change: &PositionChange,
) -> Result<Option<(String, String)>> {
    let title = written(
        "title",
        &before.title,
        change.title.as_deref(),
        before.title_from,
    )?;
    let department = written(
        "department",
        &before.department,
        change.department.as_deref(),
        before.department_from,
    )?;
    if title == before.title && department == before.department {
        return Ok(None);
    }
    sqlx::query(WRITE)
        .bind(person)
        .bind(&title)
        .bind(&department)
        .execute(tx)
        .await?;
    Ok(Some((title, department)))
}

fn trail(
    by: &By<'_>,
    app: Option<&str>,
    person: i64,
    before: Held,
    after: (String, String),
) -> Event {
    let (title, department) = after;
    let named = app.map(|app| ("app", app.to_owned()));
    let mut details: HashMap<_, _> = named.into_iter().collect();
    if title != before.title {
        details.insert("title", title);
        details.insert("titleBefore", before.title);
    }
    if department != before.department {
        details.insert("department", department);
        details.insert("departmentBefore", before.department);
    }
    by.event(CHANGED, Outcome::Ok)
        .about("user", &person.to_string(), &before.username)
        .with(
            details
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        )
}

pub async fn set_through_app(
    db: &PgPool,
    by: &By<'_>,
    app: &str,
    person: i64,
    change: &PositionChange,
) -> Result<()> {
    let (mut tx, _) = by.begin_administering(db).await?;
    if changeable_of(&mut tx, &[person]).await?.is_empty() {
        return Err(Error::NotFound);
    }
    let before = held(&mut tx, person).await?;
    if let Some(after) = write(&mut tx, person, &before, change).await? {
        append(&mut tx, &[trail(by, Some(app), person, before, after)]).await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn changeable(
    db: &PgPool,
    by: &By<'_>,
    people: &[i64],
) -> Result<HashMap<i64, Changeable>> {
    let mut c = db.acquire().await?;
    by.administering(&mut c).await?;
    changeable_of(&mut c, people).await
}

async fn changeable_of(c: &mut PgConnection, people: &[i64]) -> Result<HashMap<i64, Changeable>> {
    let found: Vec<(i64, bool, bool)> = sqlx::query_as(VISIBLE).bind(people).fetch_all(c).await?;
    Ok(found
        .into_iter()
        .map(|(id, title, department)| (id, Changeable { title, department }))
        .collect())
}

pub async fn is_own_position(c: &mut PgConnection) -> Result<bool> {
    let stored = settings(c, &[OWN_POSITION]).await?;
    Ok(stored.get(OWN_POSITION).map(String::as_str) == Some("true"))
}

pub async fn set_own(db: &PgPool, by: &By<'_>, person: i64, change: &PositionChange) -> Result<()> {
    let mut tx = db.begin().await?;
    if !is_own_position(&mut tx).await? {
        return Err(Error::Forbidden);
    }
    let before = held(&mut tx, person).await?;
    if let Some(after) = write(&mut tx, person, &before, change).await? {
        append(&mut tx, &[trail(by, None, person, before, after)]).await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn sources(c: &mut PgConnection) -> Result<HashMap<i64, String>> {
    let found: Vec<(i64, String)> = sqlx::query_as("SELECT id, label FROM oidc_providers")
        .fetch_all(c)
        .await?;
    Ok(found.into_iter().collect())
}

pub(crate) async fn let_go(
    tx: &mut PgConnection,
    provider: i64,
    fields: Changeable,
    person: Option<i64>,
) -> Result<()> {
    sqlx::query(LET_GO)
        .bind(provider)
        .bind(fields.title)
        .bind(fields.department)
        .bind(person)
        .execute(tx)
        .await?;
    Ok(())
}

fn delivered(
    provider: i64,
    claim: Option<&str>,
    told: &Told,
    (held, from): (&str, Option<i64>),
) -> (String, Option<i64>) {
    let told = match told {
        Told::Text(text) => one_line(text).chars().take(MAX_POSITION).collect(),
        Told::Nothing => String::new(),
        Told::Unclear => return (held.to_owned(), from),
    };
    match (claim, told.trim_end()) {
        (Some(_), "") if from == Some(provider) => (String::new(), None),
        (None, _) | (_, "") => (held.to_owned(), from),
        (_, text) => (text.to_owned(), Some(provider)),
    }
}

pub(crate) async fn deliver(
    db: &PgPool,
    provider: &Provider,
    claims: &SsoClaims,
    user: User,
) -> Result<User> {
    let title = delivered(
        provider.id,
        provider.claim_title.as_deref(),
        &claims.title,
        (&user.title, user.title_from),
    );
    let department = delivered(
        provider.id,
        provider.claim_department.as_deref(),
        &claims.department,
        (&user.department, user.department_from),
    );
    let is_held = (&title.0, title.1) == (&user.title, user.title_from)
        && (&department.0, department.1) == (&user.department, user.department_from);
    if is_held {
        return Ok(user);
    }
    Ok(sqlx::query_as(DELIVER)
        .bind(user.id)
        .bind(title.0)
        .bind(title.1)
        .bind(department.0)
        .bind(department.1)
        .fetch_one(db)
        .await?)
}

#[cfg(test)]
mod tests {
    use super::{delivered, is_too_long, one_line};
    use crate::identity::Told;

    #[test]
    fn a_title_is_one_line_however_it_arrives() {
        for hidden in ["\u{202e}Head of sales", "Head\u{2066} of sales\u{200b}"] {
            assert_eq!(one_line(hidden), "Head of sales");
        }
        assert_eq!(one_line("  Head\r\n of\t sales\u{2028}"), "Head of sales");
        assert!(!is_too_long(&format!("{}\n\n", "ä".repeat(100))));
        assert!(is_too_long(&"ä".repeat(101)));
    }

    #[test]
    fn a_claim_is_taken_shortened_and_let_go_when_it_no_longer_comes() {
        let text = |text: &str| Told::Text(text.to_owned());
        let taken = delivered(7, Some("job"), &text(&"x".repeat(300)), ("", None));
        assert_eq!((taken.0.len(), taken.1), (100, Some(7)));
        let gone = delivered(7, Some("job"), &Told::Nothing, ("Cook", Some(7)));
        assert_eq!(gone, (String::new(), None));
        let of_another = delivered(7, Some("job"), &Told::Nothing, ("Cook", Some(8)));
        assert_eq!(of_another, ("Cook".to_owned(), Some(8)));
        let by_hand = delivered(7, Some("job"), &text("  "), ("Cook", None));
        assert_eq!(by_hand, ("Cook".to_owned(), None));
        let without = delivered(7, None, &text("Chef"), ("Cook", Some(8)));
        assert_eq!(without, ("Cook".to_owned(), Some(8)));
    }

    #[test]
    fn what_cannot_be_read_leaves_what_was_delivered() {
        let left = delivered(7, Some("job"), &Told::Unclear, ("Cook", Some(7)));
        assert_eq!(left, ("Cook".to_owned(), Some(7)));
        let by_hand = delivered(7, Some("job"), &Told::Unclear, ("Cook", None));
        assert_eq!(by_hand, ("Cook".to_owned(), None));
    }
}
