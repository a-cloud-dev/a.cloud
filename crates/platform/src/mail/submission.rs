use acloud_core::capabilities::{
    CallBlobs, Capabilities, Invocation, MailAddressee, MailAttachment, MailDraft, MailIdentity,
    MailSource, SendRequest, Submitted,
};
use acloud_runtime::{Fault, Val};

use crate::convert::{
    amount, field, listed, malformed, optional, optional_text, optional_value, record, records,
    string, text, texts,
};
use crate::fault;

fn addressee(value: &Val) -> Result<MailAddressee, Fault> {
    Ok(MailAddressee {
        name: text(field(value, "name")?)?.to_owned(),
        address: text(field(value, "address")?)?.to_owned(),
    })
}

fn attachment(value: &Val) -> Result<MailAttachment, Fault> {
    let source = match field(value, "content")? {
        Val::Variant(name, Some(found)) if name == "blob" => {
            MailSource::Blob(text(found)?.to_owned())
        }
        Val::Variant(name, Some(found)) if name == "part" => MailSource::Part {
            message: text(field(found, "message")?)?.to_owned(),
            index: amount(field(found, "index")?)?,
        },
        _ => return Err(malformed()),
    };
    Ok(MailAttachment {
        source,
        content_id: optional_text(field(value, "content-id")?)?.map(str::to_owned),
    })
}

fn owned(value: &Val) -> Result<Option<String>, Fault> {
    Ok(optional_text(value)?.map(str::to_owned))
}

fn draft(value: &Val) -> Result<MailDraft, Fault> {
    Ok(MailDraft {
        identity: text(field(value, "identity")?)?.to_owned(),
        to: records(field(value, "recipients")?, addressee)?,
        cc: records(field(value, "copies")?, addressee)?,
        bcc: records(field(value, "blind-copies")?, addressee)?,
        subject: text(field(value, "subject")?)?.to_owned(),
        text: text(field(value, "text")?)?.to_owned(),
        document: owned(field(value, "document")?)?,
        quotes: owned(field(value, "quotes")?)?,
        in_reply_to: owned(field(value, "in-reply-to")?)?,
        attachments: records(field(value, "attachments")?, attachment)?,
    })
}

fn request(content: &Val, options: &Val) -> Result<SendRequest, Fault> {
    let send_at = match optional_value(field(options, "send-at")?)? {
        Some(Val::U64(at)) => Some(i64::try_from(*at).unwrap_or(i64::MAX)),
        Some(_) => return Err(malformed()),
        None => None,
    };
    Ok(SendRequest {
        draft: draft(content)?,
        replaces: owned(field(options, "replaces")?)?,
        key: text(field(options, "key")?)?.to_owned(),
        send_at,
        undo_seconds: amount(field(options, "undo-seconds")?)?,
    })
}

fn identity(found: MailIdentity) -> Val {
    record(vec![
        ("address", string(found.address)),
        ("name", string(found.name)),
        ("is-default", Val::Bool(found.is_default)),
    ])
}

fn submitted(found: Submitted) -> Val {
    let recipients = found
        .addresses
        .into_iter()
        .zip(found.statuses)
        .zip(found.details)
        .map(|((address, status), detail)| {
            record(vec![
                ("address", string(address)),
                ("status", string(status)),
                ("detail", string(detail)),
            ])
        })
        .collect();
    record(vec![
        ("id", string(found.id.to_string())),
        ("state", Val::Enum(found.state)),
        (
            "send-at",
            Val::U64(u64::try_from(found.send_at).unwrap_or_default()),
        ),
        ("subject", string(found.subject)),
        ("recipients", Val::List(recipients)),
        ("error", string(found.error)),
        (
            "draft",
            optional(found.draft.map(|id| string(id.to_string()))),
        ),
    ])
}

pub(crate) async fn call(
    capabilities: &Capabilities,
    invocation: &Invocation,
    blobs: &CallBlobs,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let answered = match (function, args) {
        ("identities", []) => capabilities
            .mail_identities(invocation)
            .await
            .map(|found| Some(listed(found, identity))),
        ("save-draft", [content, replaces, key]) => capabilities
            .save_mail_draft(
                invocation,
                &draft(content)?,
                optional_text(replaces)?,
                text(key)?,
                blobs,
            )
            .await
            .map(|id| Some(string(id))),
        ("send", [content, options]) => capabilities
            .send_mail(invocation, &request(content, options)?, blobs)
            .await
            .map(|sent| Some(submitted(sent))),
        ("cancel", [id]) => capabilities
            .cancel_mail(invocation, text(id)?)
            .await
            .map(|()| None),
        ("submissions", [ids]) => capabilities
            .mail_submissions(invocation, &texts(ids)?)
            .await
            .map(|found| Some(listed(found, submitted))),
        _ => return Err(malformed()),
    };
    answered.map_err(fault)
}
