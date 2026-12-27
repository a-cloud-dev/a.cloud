use wash_runtime::engine::ctx::SharedCtx;
use wasmtime::{
    Store,
    component::{ComponentType, Lift, Lower, Val, WasmList},
};

use super::{Answered, Handler, copied};
use crate::{error::Result, limits::Limits};

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
pub(super) struct Header {
    name: String,
    value: String,
}

#[derive(ComponentType, Lower)]
#[component(record)]
pub(super) struct Blob {
    id: String,
    name: String,
    #[component(name = "media-type")]
    media_type: String,
    size: u64,
}

#[derive(ComponentType, Lower)]
#[component(variant)]
pub(super) enum ServeContent {
    #[component(name = "text")]
    Text(String),
    #[component(name = "bytes")]
    Bytes(Vec<u8>),
    #[component(name = "blob")]
    Blob(Blob),
}

#[derive(ComponentType, Lower)]
#[component(record)]
pub(super) struct ServeRequest {
    method: String,
    path: String,
    query: String,
    headers: Vec<Header>,
    body: ServeContent,
}

#[derive(ComponentType, Lift)]
#[component(variant)]
pub(super) enum ServeBody {
    #[component(name = "text")]
    Text(String),
    #[component(name = "bytes")]
    Bytes(WasmList<u8>),
    #[component(name = "blob")]
    Blob(String),
}

#[derive(ComponentType, Lift)]
#[component(record)]
pub(super) struct ServeResponse {
    status: u16,
    headers: Vec<Header>,
    body: ServeBody,
}

#[derive(ComponentType, Lower, Clone, Copy)]
#[component(enum)]
#[repr(u8)]
pub(super) enum Method {
    #[component(name = "get")]
    Get,
    #[component(name = "head")]
    Head,
    #[component(name = "post")]
    Post,
    #[component(name = "put")]
    Put,
    #[component(name = "patch")]
    Patch,
    #[component(name = "delete")]
    Delete,
    #[component(name = "options")]
    Options,
}

#[derive(ComponentType, Lower)]
#[component(variant)]
pub(super) enum HttpContent {
    #[component(name = "bytes")]
    Bytes(Vec<u8>),
    #[component(name = "blob")]
    Blob(Blob),
}

#[derive(ComponentType, Lower)]
#[component(record)]
pub(super) struct HttpRequest {
    method: Method,
    path: String,
    query: String,
    headers: Vec<Header>,
    body: HttpContent,
}

#[derive(ComponentType, Lift)]
#[component(variant)]
pub(super) enum HttpBody {
    #[component(name = "bytes")]
    Bytes(WasmList<u8>),
    #[component(name = "blob")]
    Blob(String),
}

#[derive(ComponentType, Lift)]
#[component(record)]
pub(super) struct HttpResponse {
    status: u16,
    headers: Vec<Header>,
    body: HttpBody,
}

#[derive(ComponentType, Lower)]
#[component(record)]
pub(super) struct Delivery {
    name: String,
    about: String,
    body: Vec<u8>,
    attempt: u32,
}

fn field<'a>(of: &'a Val, wanted: &str) -> Option<&'a Val> {
    let Val::Record(fields) = of else {
        return None;
    };
    fields
        .iter()
        .find(|(name, _)| name == wanted)
        .map(|(_, value)| value)
}

fn text(of: &Val, wanted: &str) -> Option<String> {
    match field(of, wanted)? {
        Val::String(found) => Some(found.clone()),
        _ => None,
    }
}

fn headers(of: &Val) -> Option<Vec<Header>> {
    let Val::List(found) = field(of, "headers")? else {
        return None;
    };
    found
        .iter()
        .map(|one| {
            Some(Header {
                name: text(one, "name")?,
                value: text(one, "value")?,
            })
        })
        .collect()
}

fn case(of: &Val) -> Option<(&str, &Val)> {
    let Val::Variant(name, Some(payload)) = field(of, "body")? else {
        return None;
    };
    Some((name, payload))
}

fn blob(of: &Val) -> Option<Blob> {
    let Val::U64(size) = *field(of, "size")? else {
        return None;
    };
    Some(Blob {
        id: text(of, "id")?,
        name: text(of, "name")?,
        media_type: text(of, "media-type")?,
        size,
    })
}

fn record(fields: [(&str, Val); 3]) -> Val {
    Val::Record(fields.map(|(name, value)| (name.to_owned(), value)).into())
}

fn response(status: u16, headers: Vec<Header>, body: (&str, Val)) -> Vec<Val> {
    let headers = headers
        .into_iter()
        .map(|one| {
            Val::Record(vec![
                ("name".to_owned(), Val::String(one.name)),
                ("value".to_owned(), Val::String(one.value)),
            ])
        })
        .collect();
    let (case, payload) = body;
    let body = Val::Variant(case.to_owned(), Some(Box::new(payload)));
    vec![record([
        ("status", Val::U16(status)),
        ("headers", Val::List(headers)),
        ("body", body),
    ])]
}

fn empty() -> Val {
    Val::List(Vec::new())
}

impl Handler for ServeRequest {
    type Answer = ServeResponse;

    fn read(argument: &Val, block: Option<&[u8]>) -> Option<Self> {
        let body = match case(argument)? {
            ("text", Val::String(found)) => ServeContent::Text(found.clone()),
            ("bytes", Val::List(_)) => ServeContent::Bytes(block?.to_vec()),
            ("blob", found) => ServeContent::Blob(blob(found)?),
            _ => return None,
        };
        Some(Self {
            method: text(argument, "method")?,
            path: text(argument, "path")?,
            query: text(argument, "query")?,
            headers: headers(argument)?,
            body,
        })
    }

    fn answered(
        answer: ServeResponse,
        store: &Store<SharedCtx>,
        limits: &Limits,
    ) -> Result<Answered> {
        let (body, block) = match answer.body {
            ServeBody::Text(found) => (("text", Val::String(found)), None),
            ServeBody::Blob(id) => (("blob", Val::String(id)), None),
            ServeBody::Bytes(found) => (("bytes", empty()), Some(copied(&found, store, limits)?)),
        };
        Ok(Answered {
            results: response(answer.status, answer.headers, body),
            block,
        })
    }
}

impl Handler for HttpRequest {
    type Answer = HttpResponse;

    fn read(argument: &Val, block: Option<&[u8]>) -> Option<Self> {
        let Val::Enum(method) = field(argument, "method")? else {
            return None;
        };
        let method = match method.as_str() {
            "get" => Method::Get,
            "head" => Method::Head,
            "post" => Method::Post,
            "put" => Method::Put,
            "patch" => Method::Patch,
            "delete" => Method::Delete,
            "options" => Method::Options,
            _ => return None,
        };
        let body = match case(argument)? {
            ("bytes", Val::List(_)) => HttpContent::Bytes(block?.to_vec()),
            ("blob", found) => HttpContent::Blob(blob(found)?),
            _ => return None,
        };
        Some(Self {
            method,
            path: text(argument, "path")?,
            query: text(argument, "query")?,
            headers: headers(argument)?,
            body,
        })
    }

    fn answered(
        answer: HttpResponse,
        store: &Store<SharedCtx>,
        limits: &Limits,
    ) -> Result<Answered> {
        let (body, block) = match answer.body {
            HttpBody::Blob(id) => (("blob", Val::String(id)), None),
            HttpBody::Bytes(found) => (("bytes", empty()), Some(copied(&found, store, limits)?)),
        };
        Ok(Answered {
            results: response(answer.status, answer.headers, body),
            block,
        })
    }
}

impl Handler for Delivery {
    type Answer = std::result::Result<(), String>;

    fn read(argument: &Val, block: Option<&[u8]>) -> Option<Self> {
        let Val::U32(attempt) = *field(argument, "attempt")? else {
            return None;
        };
        Some(Self {
            name: text(argument, "name")?,
            about: text(argument, "about")?,
            body: block?.to_vec(),
            attempt,
        })
    }

    fn answered(answer: Self::Answer, _: &Store<SharedCtx>, _: &Limits) -> Result<Answered> {
        let answer = match answer {
            Ok(()) => Ok(None),
            Err(reason) => Err(Some(Box::new(Val::String(reason)))),
        };
        Ok(Answered {
            results: vec![Val::Result(answer)],
            block: None,
        })
    }
}
