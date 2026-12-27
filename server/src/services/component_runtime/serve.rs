use acloud_platform::PluginBlob;
use acloud_rights::{Error as CapabilityError, Result as CapabilityResult};
use acloud_runtime::{Authorizer, Caller, Digest, EntryRequest, Lent, Naming, PluginId, Val};
use tokio_util::sync::CancellationToken;

use super::engine::{CALL_TIMEOUT, Endpoint, SERVE_INTERFACE};
use super::failure::RuntimeFailure;
use super::flight::Flight;
use super::wire::{field, header, header_value, record};

pub(crate) const SERVE_VALUE_BYTES: usize = 8 * 1024 * 1024;

pub(crate) enum Content {
    Text(String),
    Bytes(Vec<u8>),
    Blob(PluginBlob),
}

pub(crate) struct ServedRequest {
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) query: String,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Content,
}

pub(crate) enum Answer {
    Bytes(Vec<u8>),
    Blob(String),
    Made(Lent),
}

pub(crate) struct ServedReply {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Answer,
}

fn case(name: &str, value: Val) -> Val {
    Val::Variant(name.to_owned(), Some(Box::new(value)))
}

fn content(body: Content) -> Val {
    match body {
        Content::Text(text) => case("text", Val::String(text)),
        Content::Bytes(bytes) => case("bytes", Val::List(bytes.into_iter().map(Val::U8).collect())),
        Content::Blob(blob) => case(
            "blob",
            record([
                ("id", Val::String(blob.id)),
                ("name", Val::String(blob.name)),
                ("media-type", Val::String(blob.media_type)),
                ("size", Val::U64(blob.size)),
            ]),
        ),
    }
}

fn request_value(request: ServedRequest) -> Val {
    let headers = request.headers.into_iter().map(header_value).collect();
    record([
        ("method", Val::String(request.method)),
        ("path", Val::String(request.path)),
        ("query", Val::String(request.query)),
        ("headers", Val::List(headers)),
        ("body", content(request.body)),
    ])
}

fn answer(body: Val) -> Option<Answer> {
    let Val::Variant(case, Some(payload)) = body else {
        return None;
    };
    match (case.as_str(), *payload) {
        ("text", Val::String(text)) => Some(Answer::Bytes(text.into_bytes())),
        ("blob", Val::String(id)) => Some(Answer::Blob(id)),
        ("bytes", Val::List(bytes)) => bytes
            .into_iter()
            .map(|byte| match byte {
                Val::U8(byte) => Some(byte),
                _ => None,
            })
            .collect::<Option<_>>()
            .map(Answer::Bytes),
        _ => None,
    }
}

fn named(results: &[Val]) -> Option<&str> {
    let [Val::Record(fields)] = results else {
        return None;
    };
    let (_, body) = fields.iter().find(|(name, _)| name == "body")?;
    match body {
        Val::Variant(case, Some(id)) if case == "blob" => match &**id {
            Val::String(id) => Some(id),
            _ => None,
        },
        _ => None,
    }
}

fn reply(results: Vec<Val>) -> Option<ServedReply> {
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
    Some(ServedReply {
        status,
        headers: headers.into_iter().map(header).collect::<Option<_>>()?,
        body: answer(body)?,
    })
}

impl Flight {
    pub(crate) async fn serve(
        &self,
        plugin: &str,
        caller: Caller,
        request: ServedRequest,
    ) -> Result<ServedReply, RuntimeFailure> {
        let lease = self.lease().await?;
        let endpoint = Endpoint {
            interface: SERVE_INTERFACE,
            function: "handle",
            missing: "answers no paths",
            exported: lease.serving.serve_plugins.contains(plugin),
            value_bytes: Some(SERVE_VALUE_BYTES),
            timeout: CALL_TIMEOUT,
        };
        let files = match &request.body {
            Content::Blob(blob) => vec![blob.id.clone()],
            Content::Text(_) | Content::Bytes(_) => Vec::new(),
        };
        let args = vec![request_value(request)];
        let cancel = CancellationToken::new();
        let sent = (args, files, Some(named as Naming));
        let called = self
            .engine()
            .call(&lease, plugin, endpoint, caller, sent, cancel)
            .await?;
        let mut answered = reply(called.results).ok_or(RuntimeFailure::Malformed)?;
        if let Some(lent) = called.lent {
            answered.body = Answer::Made(lent);
        }
        Ok(answered)
    }

    pub(crate) async fn may_serve(&self, plugin: &str, caller: &Caller) -> bool {
        let Ok(lease) = self.lease().await else {
            return false;
        };
        let Ok(digest) = self.engine().digest_of(&lease, plugin, caller).await else {
            return false;
        };
        let entry = EntryRequest {
            caller: caller.clone(),
            generation: lease.serving.id.clone(),
            plugin: PluginId::new(plugin),
            digest: Digest::new(digest),
            interface: SERVE_INTERFACE.to_owned(),
            function: "handle".to_owned(),
        };
        self.engine()
            .authority
            .authorize_entry(&entry)
            .await
            .is_ok()
    }

    pub(crate) async fn discard_upload(
        &self,
        plugin: &str,
        caller: &Caller,
        id: &str,
    ) -> CapabilityResult<()> {
        let by = super::page_files::uploader(plugin, caller).ok_or(CapabilityError::Denied)?;
        self.engine()
            .services
            .capabilities
            .uploads
            .discard(by, id)
            .await
    }
}
