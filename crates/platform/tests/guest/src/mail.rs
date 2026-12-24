use crate::acloud::platform::{mail, mail_delivery, mail_submission, types};
use crate::failed;

fn optional(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_owned())
}

fn threads(step: &[&str]) -> Result<String, String> {
    let [mailbox, text, after, limit] = step else {
        return Err(failed("invalid", "threads"));
    };
    let wanted = mail::Query {
        mailbox: optional(mailbox),
        text: (*text).to_owned(),
        label: String::new(),
        unread: false,
        starred: false,
    };
    page(&wanted, optional(after).as_deref(), limit)
}

fn marked(mark: &str) -> Result<String, String> {
    let wanted = mail::Query {
        mailbox: None,
        text: String::new(),
        label: mark.strip_prefix("label=").unwrap_or_default().to_owned(),
        unread: mark == "unread",
        starred: mark == "starred",
    };
    page(&wanted, None, "10")
}

fn page(wanted: &mail::Query, after: Option<&str>, limit: &str) -> Result<String, String> {
    let page =
        mail::threads(wanted, after, limit.parse().unwrap_or(10)).map_err(errors!(types))?;
    let shown: Vec<String> = page
        .items
        .iter()
        .map(|t| {
            format!(
                "{}:{}:{}/{}:{}",
                t.id, t.subject, t.unread, t.messages, t.message
            )
        })
        .collect();
    Ok(format!(
        "{}#{}",
        shown.join(","),
        page.next.unwrap_or_default()
    ))
}

fn mailboxes() -> Result<String, String> {
    let found = mail::mailboxes().map_err(errors!(types))?;
    let shown = found
        .iter()
        .map(|m| format!("{}={}:{}/{}", m.name, m.id, m.unread, m.total));
    Ok(shown.collect::<Vec<_>>().join(","))
}

fn read(id: &str) -> Result<String, String> {
    let found = mail::messages(&[id.to_owned()]).map_err(errors!(types))?;
    let shown = found.iter().map(|message| {
        let parts: Vec<String> = message.parts.iter().map(|part| part.name.clone()).collect();
        format!(
            "{}|{}|{}|{}",
            message.header.subject,
            message.text.trim(),
            message.header.is_read,
            parts.join("+")
        )
    });
    Ok(shown.collect::<Vec<_>>().join(";"))
}

fn display(id: &str) -> Result<String, String> {
    let found = mail::display(id).map_err(errors!(types))?;
    Ok(format!("{}|{}", found.remote_pictures, found.blocks))
}

fn reply(from: &str, to: &str, message: &str) -> Result<String, String> {
    let mut content = draft(from, to, "Re");
    content.document = Some(
        r#"{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Agreed","marks":[{"type":"bold"}]}]}]}"#
            .to_owned(),
    );
    content.quotes = Some(message.to_owned());
    mail_submission::save_draft(&content, None, "reply").map_err(errors!(types))
}

fn selection(thread: &str) -> mail::Selection {
    mail::Selection {
        threads: vec![thread.to_owned()],
        messages: Vec::new(),
        mailbox: None,
    }
}

fn changes(token: &str) -> Result<String, String> {
    let found = mail::changes_since(optional(token).as_deref(), 100).map_err(errors!(types))?;
    let threads: Vec<String> = found
        .threads
        .iter()
        .map(|change| format!("{}:{}", change.thread, change.gone))
        .collect();
    Ok(format!("{}#{}", found.token, threads.join(",")))
}

fn draft(identity: &str, to: &str, subject: &str) -> mail_submission::Draft {
    mail_submission::Draft {
        identity: identity.to_owned(),
        recipients: vec![mail::Address {
            name: String::new(),
            address: to.to_owned(),
        }],
        copies: Vec::new(),
        blind_copies: Vec::new(),
        subject: subject.to_owned(),
        text: "Hello".to_owned(),
        document: None,
        quotes: None,
        in_reply_to: None,
        attachments: Vec::new(),
    }
}

fn submission(sent: &mail_submission::Submission) -> String {
    let state = match sent.state {
        mail_submission::State::Waiting => "waiting",
        mail_submission::State::Sending => "sending",
        mail_submission::State::Sent => "sent",
        mail_submission::State::Failed => "failed",
    };
    format!(
        "{}:{state}:{}",
        sent.id,
        sent.draft.clone().unwrap_or_default()
    )
}

fn send(from: &str, to: &str, subject: &str, key: &str) -> Result<String, String> {
    let options = mail_submission::SendOptions {
        replaces: None,
        key: key.to_owned(),
        send_at: None,
        undo_seconds: 60,
    };
    mail_submission::send(&draft(from, to, subject), &options)
        .map(|sent| submission(&sent))
        .map_err(errors!(types))
}

fn settings() -> Result<String, String> {
    let rules = mail_delivery::get_rules().map_err(errors!(types))?;
    let vacation = mail_delivery::get_vacation().map_err(errors!(types))?;
    let signature = mail_delivery::get_signature().map_err(errors!(types))?;
    Ok(format!("{}|{}|{signature}", rules.len(), vacation.enabled))
}

fn configure(target: &str, signature: &str) -> Result<String, String> {
    let rule = mail_delivery::Rule {
        field: mail_delivery::Field::Subject,
        contains: "invoice".to_owned(),
        action: mail_delivery::Action::MoveTo(target.to_owned()),
        enabled: true,
    };
    mail_delivery::set_rules(&[rule]).map_err(errors!(types))?;
    mail_delivery::set_vacation(&mail_delivery::Vacation {
        enabled: true,
        subject: "Away".to_owned(),
        text: "Back soon".to_owned(),
        start: None,
        end: None,
    })
    .map_err(errors!(types))?;
    mail_delivery::set_signature(signature).map_err(errors!(types))?;
    settings()
}

pub(crate) fn mailing(step: &[&str]) -> Option<Result<String, String>> {
    let done = |()| String::new();
    Some(match step {
        ["mailboxes"] => mailboxes(),
        ["threads", rest @ ..] => threads(rest),
        ["marked", mark] => marked(mark),
        ["read", id] => read(id),
        ["changes", token] => changes(token),
        ["display", id] => display(id),
        ["reply", from, to, message] => reply(from, to, message),
        ["star", thread] => mail::mark(
            &selection(thread),
            &mail::Marks {
                is_read: Some(true),
                is_starred: Some(true),
                add_labels: vec!["work".to_owned()],
                remove_labels: Vec::new(),
            },
        )
        .map(done)
        .map_err(errors!(types)),
        ["move", thread, mailbox] => mail::move_to(&selection(thread), mailbox)
            .map(done)
            .map_err(errors!(types)),
        ["remove", thread] => mail::remove(&selection(thread))
            .map(done)
            .map_err(errors!(types)),
        ["part", message, index] => mail::open_part(message, index.parse().unwrap_or_default())
            .map(|blob| format!("{}:{}", blob.name, blob.size))
            .map_err(errors!(types)),
        ["draft", from, to, subject, key] => {
            mail_submission::save_draft(&draft(from, to, subject), None, key)
                .map_err(errors!(types))
        }
        ["send", from, to, subject, key] => send(from, to, subject, key),
        ["cancel", id] => mail_submission::cancel(id)
            .map(done)
            .map_err(errors!(types)),
        ["settings"] => settings(),
        ["configure", target, signature] => configure(target, signature),
        _ => return None,
    })
}
