use acloud_core::capabilities::PlatformTransaction;
use acloud_runtime::{Fault, Val};
use acloud_store::{ColumnType, Rows, Value};

use crate::convert::{case, list, malformed, record, string, text};
use crate::fault;

const TYPES: [(&str, ColumnType); 11] = [
    ("boolean", ColumnType::Boolean),
    ("int32", ColumnType::Int32),
    ("int64", ColumnType::Int64),
    ("double", ColumnType::Float64),
    ("text", ColumnType::Text),
    ("bytes", ColumnType::Bytes),
    ("uuid", ColumnType::Uuid),
    ("json", ColumnType::Json),
    ("timestamp", ColumnType::Timestamp),
    ("date", ColumnType::Date),
    ("numeric", ColumnType::Numeric),
];

fn kind_name(kind: ColumnType) -> Val {
    let name = TYPES
        .iter()
        .find(|(_, found)| *found == kind)
        .map_or("text", |(name, _)| name);
    Val::Enum(name.to_owned())
}

fn null(value: &Val) -> Result<Value, Fault> {
    let Val::Enum(name) = value else {
        return Err(malformed());
    };
    TYPES
        .iter()
        .find(|(found, _)| found == name)
        .map(|(_, kind)| Value::Null(*kind))
        .ok_or_else(malformed)
}

fn bytes(value: &Val) -> Result<Vec<u8>, Fault> {
    list(value)?
        .iter()
        .map(|item| match item {
            Val::U8(byte) => Ok(*byte),
            _ => Err(malformed()),
        })
        .collect()
}

fn parameter(value: &Val) -> Result<Value, Fault> {
    let Val::Variant(name, Some(payload)) = value else {
        return Err(malformed());
    };
    let owned = |payload: &Val| text(payload).map(str::to_owned);
    Ok(match (name.as_str(), payload.as_ref()) {
        ("null", kind) => null(kind)?,
        ("boolean", Val::Bool(flag)) => Value::Boolean(*flag),
        ("int32", Val::S32(number)) => Value::Int32(*number),
        ("int64", Val::S64(number)) => Value::Int64(*number),
        ("double", Val::Float64(number)) => Value::Float64(*number),
        ("text", payload) => Value::Text(owned(payload)?),
        ("bytes", payload) => Value::Bytes(bytes(payload)?),
        ("uuid", payload) => Value::Uuid(owned(payload)?),
        ("json", payload) => Value::Json(owned(payload)?),
        ("timestamp", Val::S64(micros)) => Value::Timestamp(*micros),
        ("date", Val::S32(days)) => Value::Date(*days),
        ("numeric", payload) => Value::Numeric(owned(payload)?),
        _ => return Err(malformed()),
    })
}

fn value(found: Value) -> Val {
    match found {
        Value::Null(kind) => case("null", kind_name(kind)),
        Value::Boolean(flag) => case("boolean", Val::Bool(flag)),
        Value::Int32(number) => case("int32", Val::S32(number)),
        Value::Int64(number) => case("int64", Val::S64(number)),
        Value::Float64(number) => case("double", Val::Float64(number)),
        Value::Text(text) => case("text", string(text)),
        Value::Bytes(bytes) => case("bytes", Val::List(bytes.into_iter().map(Val::U8).collect())),
        Value::Uuid(text) => case("uuid", string(text)),
        Value::Json(text) => case("json", string(text)),
        Value::Timestamp(micros) => case("timestamp", Val::S64(micros)),
        Value::Date(days) => case("date", Val::S32(days)),
        Value::Numeric(text) => case("numeric", string(text)),
    }
}

fn rows(found: Rows) -> Val {
    let columns = found
        .columns
        .into_iter()
        .map(|column| {
            record(vec![
                ("name", string(column.name)),
                ("kind", kind_name(column.kind)),
            ])
        })
        .collect();
    let lines = found
        .rows
        .into_iter()
        .map(|row| Val::List(row.into_iter().map(value).collect()))
        .collect();
    record(vec![
        ("columns", Val::List(columns)),
        ("rows", Val::List(lines)),
        ("affected", Val::U64(found.affected)),
    ])
}

async fn run(
    session: &mut PlatformTransaction,
    statement: &Val,
    parameters: &Val,
) -> Result<Rows, Fault> {
    let parameters = list(parameters)?
        .iter()
        .map(parameter)
        .collect::<Result<Vec<_>, _>>()?;
    session
        .query(text(statement)?, &parameters)
        .await
        .map_err(fault)
}

pub(crate) async fn call(
    session: &mut PlatformTransaction,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("query", [statement, parameters]) => {
            Ok(Some(rows(run(session, statement, parameters).await?)))
        }
        ("execute", [statement, parameters]) => {
            let found = run(session, statement, parameters).await?;
            Ok(Some(Val::U64(found.affected)))
        }
        _ => Err(malformed()),
    }
}

pub(crate) async fn transaction(
    session: &mut PlatformTransaction,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let outcome = match (function, args) {
        ("begin", []) => session.begin().await,
        ("commit", []) => session.commit().await,
        ("rollback", []) => session.rollback().await,
        ("savepoint", []) => session.savepoint().await,
        ("release-savepoint", []) => session.release_savepoint().await,
        ("rollback-to-savepoint", []) => session.rollback_to_savepoint().await,
        _ => return Err(malformed()),
    };
    outcome.map(|()| None).map_err(fault)
}
