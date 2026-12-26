use acloud_core::capabilities::{
    MailAddressee, MailAttachment, MailDraft, MailIdentity, OutgoingMail, SendRequest, Submitted,
};
use acloud_runtime::{Fault, Val};
use async_trait::async_trait;

use crate::capability::{About, Answer, Capability, Turn, Wire, calls};
use crate::convert::{
    amount, field, listed, malformed, optional_text, optional_value, record, records, string, text,
};

fn addressee(value: &Val) -> Result<MailAddressee, Fault> {
    Ok(MailAddressee {
        name: text(field(value, "name")?)?.to_owned(),
        address: text(field(value, "address")?)?.to_owned(),
    })
}

fn attachment(value: &Val) -> Result<MailAttachment, Fault> {
    Ok(MailAttachment {
        blob: text(field(value, "blob")?)?.to_owned(),
        content_id: optional_text(field(value, "content-id")?)?.map(str::to_owned),
    })
}

fn draft(value: &Val) -> Result<MailDraft, Fault> {
    Ok(MailDraft {
        identity: text(field(value, "identity")?)?.to_owned(),
        to: records(field(value, "recipients")?, addressee)?,
        cc: records(field(value, "copies")?, addressee)?,
        bcc: records(field(value, "blind-copies")?, addressee)?,
        subject: text(field(value, "subject")?)?.to_owned(),
        text: text(field(value, "text")?)?.to_owned(),
        document: optional_text(field(value, "document")?)?.map(str::to_owned),
        attachments: records(field(value, "attachments")?, attachment)?,
    })
}

impl Wire for Box<MailDraft> {
    fn read(value: &Val) -> Result<Self, Fault> {
        draft(value).map(Box::new)
    }
}

pub(crate) struct Options {
    key: String,
    send_at: Option<i64>,
    undo_seconds: u32,
}

impl Wire for Options {
    fn read(value: &Val) -> Result<Self, Fault> {
        let send_at = match optional_value(field(value, "send-at")?)? {
            Some(Val::U64(at)) => Some(i64::try_from(*at).unwrap_or(i64::MAX)),
            Some(_) => return Err(malformed()),
            None => None,
        };
        Ok(Self {
            key: text(field(value, "key")?)?.to_owned(),
            send_at,
            undo_seconds: amount(field(value, "undo-seconds")?)?,
        })
    }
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
    ])
}

calls! { pub(crate) enum MailCall {
    reading "identities" => Identities {},
    "send" => Send { content: Box<MailDraft>, options: Options },
    "cancel" => Cancel { id: String },
    reading "submissions" => Submissions { ids: Vec<String> },
} }

pub(crate) struct Mail {
    pub(crate) outgoing: OutgoingMail,
}

#[async_trait]
impl Capability for Mail {
    const ABOUT: About = About {
        name: "mail-submission",
        wit: include_str!("../../wit/mail-submission.wit"),
    };
    type Call = MailCall;

    async fn call(&self, turn: &mut Turn<'_>, call: MailCall) -> Answer {
        let by = turn.call;
        Ok(match call {
            MailCall::Identities {} => {
                let found = self.outgoing.identities(by).await?;
                Some(listed(found, identity))
            }
            MailCall::Send { content, options } => {
                let request = SendRequest {
                    draft: *content,
                    key: options.key,
                    send_at: options.send_at,
                    undo_seconds: options.undo_seconds,
                };
                let blobs = turn.blobs.of_call();
                let sent = self.outgoing.send(by, &request, blobs).await?;
                Some(submitted(sent))
            }
            MailCall::Cancel { id } => {
                self.outgoing.cancel(by, &id).await?;
                None
            }
            MailCall::Submissions { ids } => {
                let found = self.outgoing.submissions(by, &ids).await?;
                Some(listed(found, submitted))
            }
        })
    }
}
