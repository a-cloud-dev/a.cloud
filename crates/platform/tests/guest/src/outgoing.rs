use crate::acloud::platform::{mail_submission, types};
use crate::failed;

fn draft(identity: &str, to: &str, subject: &str) -> mail_submission::Draft {
    mail_submission::Draft {
        identity: identity.to_owned(),
        recipients: to
            .split(',')
            .map(|address| mail_submission::Address {
                name: String::new(),
                address: address.to_owned(),
            })
            .collect(),
        copies: Vec::new(),
        blind_copies: Vec::new(),
        subject: subject.to_owned(),
        text: "Hello".to_owned(),
        document: None,
        attachments: Vec::new(),
    }
}

fn shown(sent: &mail_submission::Submission) -> String {
    let state = match sent.state {
        mail_submission::State::Waiting => "waiting",
        mail_submission::State::Sending => "sending",
        mail_submission::State::Sent => "sent",
        mail_submission::State::Failed => "failed",
    };
    let recipients: Vec<String> = sent
        .recipients
        .iter()
        .map(|one| format!("{}={}={}", one.address, one.status, one.detail))
        .collect();
    format!("{}:{state}:{}", sent.id, recipients.join("+"))
}

fn send(draft: &mail_submission::Draft, key: &str, undo: u32) -> Result<String, String> {
    let options = mail_submission::SendOptions {
        key: key.to_owned(),
        send_at: None,
        undo_seconds: undo,
    };
    mail_submission::send(draft, &options)
        .map(|sent| shown(&sent))
        .map_err(errors!(types))
}

fn identities() -> Result<String, String> {
    let found = mail_submission::identities().map_err(errors!(types))?;
    let all = found
        .iter()
        .map(|own| format!("{}|{}|{}", own.name, own.address, own.is_default));
    Ok(all.collect::<Vec<_>>().join(","))
}

fn submissions(ids: &str) -> Result<String, String> {
    let ids: Vec<String> = ids
        .split(',')
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect();
    let found = mail_submission::submissions(&ids).map_err(errors!(types))?;
    Ok(found.iter().map(shown).collect::<Vec<_>>().join(","))
}

pub(crate) fn sending(step: &[&str]) -> Option<Result<String, String>> {
    Some(match step {
        ["identities"] => identities(),
        ["send", from, to, subject, key] => send(&draft(from, to, subject), key, 60),
        ["send-now", from, to, subject, key] => send(&draft(from, to, subject), key, 0),
        ["send-document", from, to, document, key] => {
            let mut content = draft(from, to, "Written");
            content.document = Some((*document).to_owned());
            send(&content, key, 0)
        }
        ["send-blob", from, to, blob, key] => {
            let mut content = draft(from, to, "Invitation");
            content.attachments = vec![mail_submission::Attachment {
                blob: (*blob).to_owned(),
                content_id: None,
            }];
            send(&content, key, 0)
        }
        ["cancel", id] => mail_submission::cancel(id)
            .map(|()| String::new())
            .map_err(errors!(types)),
        ["submissions", ids] => submissions(ids),
        _ => return None,
    })
}
