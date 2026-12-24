use acloud_runtime::Val;
use bytes::Bytes;

pub(crate) struct HttpRequest {
    pub(crate) method: &'static str,
    pub(crate) path: String,
    pub(crate) query: String,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Bytes,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct HttpReply {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Vec<u8>,
}

pub(super) fn header_value((name, value): (String, String)) -> Val {
    record([("name", Val::String(name)), ("value", Val::String(value))])
}

pub(super) fn request_value(request: HttpRequest) -> Val {
    let headers = request.headers.into_iter().map(header_value);
    record([
        ("method", Val::Enum(request.method.to_owned())),
        ("path", Val::String(request.path)),
        ("query", Val::String(request.query)),
        ("headers", Val::List(headers.collect())),
        ("body", bytes_content(&request.body)),
    ])
}

fn bytes_content(body: &[u8]) -> Val {
    let bytes = body.iter().map(|byte| Val::U8(*byte)).collect();
    Val::Variant("bytes".to_owned(), Some(Box::new(Val::List(bytes))))
}

fn answered_bytes(body: Val) -> Option<Vec<u8>> {
    let Val::Variant(case, Some(payload)) = body else {
        return None;
    };
    let (true, Val::List(bytes)) = (case == "bytes", *payload) else {
        return None;
    };
    bytes.into_iter().map(byte).collect()
}

pub(super) fn reply(results: Vec<Val>) -> Option<HttpReply> {
    let [Val::Record(fields)] = <[Val; 1]>::try_from(results).ok()? else {
        return None;
    };
    let mut fields = fields.into_iter();
    let (Val::U16(status), Val::List(headers), body) = (
        field(&mut fields, "status")?,
        field(&mut fields, "headers")?,
        field(&mut fields, "body")?,
    ) else {
        return None;
    };
    Some(HttpReply {
        status,
        headers: headers.into_iter().map(header).collect::<Option<_>>()?,
        body: answered_bytes(body)?,
    })
}

pub(super) fn field(fields: &mut impl Iterator<Item = (String, Val)>, wanted: &str) -> Option<Val> {
    fields
        .next()
        .filter(|(name, _)| name == wanted)
        .map(|(_, value)| value)
}

pub(super) fn record<const N: usize>(fields: [(&str, Val); N]) -> Val {
    Val::Record(fields.map(|(name, value)| (name.to_owned(), value)).into())
}

pub(super) fn header(value: Val) -> Option<(String, String)> {
    let Val::Record(fields) = value else {
        return None;
    };
    match <[(String, Val); 2]>::try_from(fields).ok()? {
        [(first, Val::String(name)), (second, Val::String(value))]
            if first == "name" && second == "value" =>
        {
            Some((name, value))
        }
        _ => None,
    }
}

fn byte(value: Val) -> Option<u8> {
    match value {
        Val::U8(byte) => Some(byte),
        _ => None,
    }
}
