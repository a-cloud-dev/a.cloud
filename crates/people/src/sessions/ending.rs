use acloud_base::Result;
use acloud_base::secret::unix_now;
use sqlx::PgConnection;

use super::SessionEnd;

#[derive(Clone, Copy, Debug)]
pub(super) enum Which<'a> {
    One(i64),
    AllBut(Option<i64>),
    Token(&'a [u8]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Told {
    ByThePerson,
    NotByThePerson,
}

pub(super) async fn end(
    c: &mut PgConnection,
    person: i64,
    which: Which<'_>,
    told: Told,
) -> Result<Vec<SessionEnd>> {
    let (id, but, token) = match which {
        Which::One(id) => (Some(id), None, None),
        Which::AllBut(id) => (None, id, None),
        Which::Token(hash) => (None, None, Some(hash)),
    };
    Ok(sqlx::query_as(include_str!("../../sql/end_sign_ins.sql"))
        .bind(person)
        .bind(id)
        .bind(but)
        .bind(token)
        .bind(unix_now())
        .bind(told == Told::ByThePerson)
        .fetch_all(c)
        .await?)
}
