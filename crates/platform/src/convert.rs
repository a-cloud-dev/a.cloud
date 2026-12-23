use acloud_runtime::{Fault, FaultKind, Val};

pub(crate) fn malformed() -> Fault {
    Fault::new(FaultKind::Invalid, "malformed call")
}

pub(crate) fn text(value: &Val) -> Result<&str, Fault> {
    match value {
        Val::String(text) => Ok(text),
        _ => Err(malformed()),
    }
}

pub(crate) fn number(value: &Val) -> Result<i64, Fault> {
    match value {
        Val::S64(number) => Ok(*number),
        _ => Err(malformed()),
    }
}

pub(crate) fn list(value: &Val) -> Result<&[Val], Fault> {
    match value {
        Val::List(items) => Ok(items),
        _ => Err(malformed()),
    }
}

pub(crate) fn bytes(values: &[Val]) -> Result<Vec<u8>, Fault> {
    values
        .iter()
        .map(|value| match value {
            Val::U8(byte) => Ok(*byte),
            _ => Err(malformed()),
        })
        .collect()
}

pub(crate) fn texts(value: &Val) -> Result<Vec<String>, Fault> {
    list(value)?
        .iter()
        .map(|item| text(item).map(str::to_owned))
        .collect()
}

pub(crate) fn field<'a>(value: &'a Val, name: &str) -> Result<&'a Val, Fault> {
    match value {
        Val::Record(fields) => fields
            .iter()
            .find(|(found, _)| found == name)
            .map(|(_, value)| value)
            .ok_or_else(malformed),
        _ => Err(malformed()),
    }
}

pub(crate) fn optional_text(value: &Val) -> Result<Option<&str>, Fault> {
    match value {
        Val::Option(found) => found.as_deref().map(text).transpose(),
        _ => Err(malformed()),
    }
}

pub(crate) fn string(value: impl Into<String>) -> Val {
    Val::String(value.into())
}

pub(crate) fn optional(value: Option<Val>) -> Val {
    Val::Option(value.map(Box::new))
}

pub(crate) fn record(fields: Vec<(&str, Val)>) -> Val {
    Val::Record(
        fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

pub(crate) fn case(name: &str, payload: Val) -> Val {
    Val::Variant(name.to_owned(), Some(Box::new(payload)))
}

pub(crate) fn strings(values: &[String]) -> Val {
    Val::List(values.iter().map(string).collect())
}

pub(crate) fn subject(value: &Val) -> Result<(String, String), Fault> {
    let kind = text(field(value, "kind")?)?.to_owned();
    Ok((kind, text(field(value, "id")?)?.to_owned()))
}

pub(crate) fn subjects(value: &Val) -> Result<Vec<(String, String)>, Fault> {
    list(value)?.iter().map(subject).collect()
}

pub(crate) fn boolean(value: &Val) -> Result<bool, Fault> {
    match value {
        Val::Bool(found) => Ok(*found),
        _ => Err(malformed()),
    }
}

pub(crate) fn amount(value: &Val) -> Result<u32, Fault> {
    match value {
        Val::U32(found) => Ok(*found),
        _ => Err(malformed()),
    }
}

pub(crate) fn optional_value(value: &Val) -> Result<Option<&Val>, Fault> {
    match value {
        Val::Option(found) => Ok(found.as_deref()),
        _ => Err(malformed()),
    }
}

pub(crate) fn records<T>(
    value: &Val,
    read: impl Fn(&Val) -> Result<T, Fault>,
) -> Result<Vec<T>, Fault> {
    list(value)?.iter().map(read).collect()
}

pub(crate) fn listed<T>(items: Vec<T>, show: impl Fn(T) -> Val) -> Val {
    Val::List(items.into_iter().map(show).collect())
}
