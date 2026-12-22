use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::types::Oid;
use sqlx::postgres::{PgArgumentBuffer, PgArguments, PgRow, PgTypeInfo};
use sqlx::{Arguments, Column as _, Encode, Postgres, Row, Type, TypeInfo as _, ValueRef};

use crate::capabilities::{CapabilityError, CapabilityResult};

const UNIX_TO_POSTGRES_DAYS: i32 = 10_957;
const UNIX_TO_POSTGRES_MICROS: i64 = 946_684_800_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnType {
    Boolean,
    Int32,
    Int64,
    Float64,
    Text,
    Bytes,
    Uuid,
    Json,
    Timestamp,
    Date,
    Numeric,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SqlValue {
    Null(ColumnType),
    Boolean(bool),
    Int32(i32),
    Int64(i64),
    Float64(f64),
    Text(String),
    Bytes(Vec<u8>),
    Uuid(String),
    Json(String),
    Timestamp(i64),
    Date(i32),
    Numeric(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    pub name: String,
    pub kind: ColumnType,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rows {
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<SqlValue>>,
    pub affected: u64,
}

fn oid(kind: ColumnType) -> u32 {
    match kind {
        ColumnType::Boolean => 16,
        ColumnType::Bytes => 17,
        ColumnType::Int64 => 20,
        ColumnType::Int32 => 23,
        ColumnType::Text => 25,
        ColumnType::Float64 => 701,
        ColumnType::Date => 1082,
        ColumnType::Timestamp => 1184,
        ColumnType::Numeric => 1700,
        ColumnType::Uuid => 2950,
        ColumnType::Json => 3802,
    }
}

struct Parameter {
    kind: ColumnType,
    bytes: Option<Vec<u8>>,
}

impl Type<Postgres> for Parameter {
    fn type_info() -> PgTypeInfo {
        PgTypeInfo::with_oid(Oid(oid(ColumnType::Text)))
    }

    fn compatible(_: &PgTypeInfo) -> bool {
        true
    }
}

impl Encode<'_, Postgres> for Parameter {
    fn encode_by_ref(&self, buffer: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        match &self.bytes {
            Some(bytes) => {
                buffer.extend_from_slice(bytes);
                Ok(IsNull::No)
            }
            None => Ok(IsNull::Yes),
        }
    }

    fn produces(&self) -> Option<PgTypeInfo> {
        Some(PgTypeInfo::with_oid(Oid(oid(self.kind))))
    }
}

fn invalid(what: &str) -> CapabilityError {
    CapabilityError::Invalid(format!("invalid {what} parameter"))
}

fn uuid_bytes(text: &str) -> CapabilityResult<Vec<u8>> {
    let hex: Vec<u8> = text.bytes().filter(|b| *b != b'-').collect();
    if hex.len() != 32 || !hex.iter().all(u8::is_ascii_hexdigit) {
        return Err(invalid("uuid"));
    }
    hex.chunks(2)
        .map(|pair| {
            std::str::from_utf8(pair)
                .ok()
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
                .ok_or_else(|| invalid("uuid"))
        })
        .collect()
}

fn text_bytes(text: &str) -> CapabilityResult<Vec<u8>> {
    if text.contains('\0') {
        return Err(invalid("text"));
    }
    Ok(text.as_bytes().to_vec())
}

fn json_bytes(text: &str) -> CapabilityResult<Vec<u8>> {
    serde_json::from_str::<serde_json::Value>(text).map_err(|_| invalid("json"))?;
    let mut bytes = vec![1];
    bytes.extend(text_bytes(text)?);
    Ok(bytes)
}

fn parameter(value: &SqlValue) -> CapabilityResult<Parameter> {
    let (kind, bytes) = match value {
        SqlValue::Null(kind) => (*kind, None),
        SqlValue::Boolean(flag) => (ColumnType::Boolean, Some(vec![u8::from(*flag)])),
        SqlValue::Int32(n) => (ColumnType::Int32, Some(n.to_be_bytes().to_vec())),
        SqlValue::Int64(n) => (ColumnType::Int64, Some(n.to_be_bytes().to_vec())),
        SqlValue::Float64(n) => (ColumnType::Float64, Some(n.to_be_bytes().to_vec())),
        SqlValue::Text(text) => (ColumnType::Text, Some(text_bytes(text)?)),
        SqlValue::Bytes(bytes) => (ColumnType::Bytes, Some(bytes.clone())),
        SqlValue::Uuid(text) => (ColumnType::Uuid, Some(uuid_bytes(text)?)),
        SqlValue::Json(text) => (ColumnType::Json, Some(json_bytes(text)?)),
        SqlValue::Timestamp(micros) => {
            let since = micros
                .checked_sub(UNIX_TO_POSTGRES_MICROS)
                .ok_or_else(|| invalid("timestamp"))?;
            (ColumnType::Timestamp, Some(since.to_be_bytes().to_vec()))
        }
        SqlValue::Date(days) => {
            let since = days
                .checked_sub(UNIX_TO_POSTGRES_DAYS)
                .ok_or_else(|| invalid("date"))?;
            (ColumnType::Date, Some(since.to_be_bytes().to_vec()))
        }
        SqlValue::Numeric(_) => {
            return Err(CapabilityError::Invalid(
                "numeric parameters are not supported".into(),
            ));
        }
    };
    Ok(Parameter { kind, bytes })
}

pub(super) fn arguments(values: &[SqlValue]) -> CapabilityResult<PgArguments> {
    let mut arguments = PgArguments::default();
    for value in values {
        arguments
            .add(parameter(value)?)
            .map_err(|_| invalid("too many"))?;
    }
    Ok(arguments)
}

fn column_type(name: &str) -> Option<ColumnType> {
    Some(match name {
        "BOOL" => ColumnType::Boolean,
        "INT2" | "INT4" => ColumnType::Int32,
        "INT8" => ColumnType::Int64,
        "FLOAT4" | "FLOAT8" => ColumnType::Float64,
        "TEXT" | "VARCHAR" | "CHAR" | "NAME" | "\"CHAR\"" | "UNKNOWN" => ColumnType::Text,
        "BYTEA" => ColumnType::Bytes,
        "UUID" => ColumnType::Uuid,
        "JSON" | "JSONB" => ColumnType::Json,
        "TIMESTAMP" | "TIMESTAMPTZ" => ColumnType::Timestamp,
        "DATE" => ColumnType::Date,
        "NUMERIC" => ColumnType::Numeric,
        _ => return None,
    })
}

fn unsupported(name: &str) -> CapabilityError {
    CapabilityError::Invalid(format!("the result type {name} is not supported, cast it"))
}

fn fixed<const N: usize>(bytes: &[u8]) -> CapabilityResult<[u8; N]> {
    bytes.try_into().map_err(|_| CapabilityError::Unavailable)
}

fn text(bytes: &[u8]) -> CapabilityResult<String> {
    String::from_utf8(bytes.to_vec()).map_err(|_| CapabilityError::Unavailable)
}

fn integer(bytes: &[u8]) -> CapabilityResult<i32> {
    match bytes.len() {
        2 => Ok(i16::from_be_bytes(fixed(bytes)?).into()),
        _ => Ok(i32::from_be_bytes(fixed(bytes)?)),
    }
}

fn float(bytes: &[u8]) -> CapabilityResult<f64> {
    match bytes.len() {
        4 => Ok(f32::from_be_bytes(fixed(bytes)?).into()),
        _ => Ok(f64::from_be_bytes(fixed(bytes)?)),
    }
}

fn uuid_text(bytes: &[u8]) -> CapabilityResult<String> {
    let value = u128::from_be_bytes(fixed(bytes)?);
    let hex = format!("{value:032x}");
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

fn numeric(bytes: &[u8]) -> CapabilityResult<String> {
    let words: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_be_bytes(*pair))
        .collect();
    let [count, weight, sign, scale, digits @ ..] = words.as_slice() else {
        return Err(CapabilityError::Unavailable);
    };
    match *sign {
        0xC000 => return Ok("NaN".into()),
        0xD000 => return Ok("Infinity".into()),
        0xF000 => return Ok("-Infinity".into()),
        _ => {}
    }
    let weight = i32::from(weight.cast_signed());
    let scale = usize::from(*scale);
    if digits.len() != usize::from(*count) || weight > 1000 || scale > 1000 {
        return Err(CapabilityError::Limit("the number is too large".into()));
    }
    let digit = |group: i32| {
        usize::try_from(group)
            .ok()
            .and_then(|at| digits.get(at))
            .copied()
            .unwrap_or(0)
    };
    let mut out = String::from(if *sign == 0x4000 { "-" } else { "" });
    if weight < 0 {
        out.push('0');
    } else {
        out.push_str(&digit(0).to_string());
        (1..=weight).for_each(|group| out.push_str(&format!("{:04}", digit(group))));
    }
    if scale > 0 {
        let fraction: String = (1..)
            .map(|step| format!("{:04}", digit(weight + step)))
            .take(scale.div_ceil(4))
            .collect();
        out.push('.');
        out.push_str(&fraction[..scale]);
    }
    Ok(out)
}

fn decoded(kind: ColumnType, name: &str, bytes: &[u8]) -> CapabilityResult<SqlValue> {
    Ok(match kind {
        ColumnType::Boolean => SqlValue::Boolean(bytes != [0]),
        ColumnType::Int32 => SqlValue::Int32(integer(bytes)?),
        ColumnType::Int64 => SqlValue::Int64(i64::from_be_bytes(fixed(bytes)?)),
        ColumnType::Float64 => SqlValue::Float64(float(bytes)?),
        ColumnType::Text => SqlValue::Text(text(bytes)?),
        ColumnType::Bytes => SqlValue::Bytes(bytes.to_vec()),
        ColumnType::Uuid => SqlValue::Uuid(uuid_text(bytes)?),
        ColumnType::Json if name == "JSONB" => {
            SqlValue::Json(text(bytes.get(1..).unwrap_or_default())?)
        }
        ColumnType::Json => SqlValue::Json(text(bytes)?),
        ColumnType::Timestamp => SqlValue::Timestamp(
            i64::from_be_bytes(fixed(bytes)?).saturating_add(UNIX_TO_POSTGRES_MICROS),
        ),
        ColumnType::Date => {
            SqlValue::Date(i32::from_be_bytes(fixed(bytes)?).saturating_add(UNIX_TO_POSTGRES_DAYS))
        }
        ColumnType::Numeric => SqlValue::Numeric(numeric(bytes)?),
    })
}

pub(super) fn columns(row: &PgRow) -> CapabilityResult<Vec<Column>> {
    row.columns()
        .iter()
        .map(|column| {
            let name = column.type_info().name();
            Ok(Column {
                name: column.name().to_owned(),
                kind: column_type(name).ok_or_else(|| unsupported(name))?,
            })
        })
        .collect()
}

pub(super) fn row(
    row: &PgRow,
    columns: &[Column],
    budget: &mut usize,
) -> CapabilityResult<Vec<SqlValue>> {
    let too_large = || CapabilityError::Limit("the result has too many bytes".into());
    columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let value = row.try_get_raw(index)?;
            if value.is_null() {
                *budget = budget.checked_sub(8).ok_or_else(too_large)?;
                return Ok(SqlValue::Null(column.kind));
            }
            let name = value.type_info().name().to_owned();
            let bytes = value.as_bytes().map_err(|_| CapabilityError::Unavailable)?;
            *budget = budget.checked_sub(bytes.len() + 8).ok_or_else(too_large)?;
            decoded(column.kind, &name, bytes)
        })
        .collect()
}
