mod delivery;
mod show;
mod submission;

pub(crate) use delivery::call as delivery;
pub(crate) use submission::call as submission;

use acloud_core::capabilities::{CallBlobs, Capabilities, Invocation, MailQuery, Marks, Selection};
use acloud_runtime::{Fault, Val};

use crate::convert::{
    amount, boolean, field, listed, malformed, optional, optional_text, optional_value, record,
    string, text, texts,
};
use crate::fault;

fn query(value: &Val) -> Result<MailQuery, Fault> {
    Ok(MailQuery {
        mailbox: optional_text(field(value, "mailbox")?)?.map(str::to_owned),
        text: text(field(value, "text")?)?.to_owned(),
        label: text(field(value, "label")?)?.to_owned(),
        unread: boolean(field(value, "unread")?)?,
        starred: boolean(field(value, "starred")?)?,
    })
}

fn selection(value: &Val) -> Result<Selection, Fault> {
    Ok(Selection {
        threads: texts(field(value, "threads")?)?,
        messages: texts(field(value, "messages")?)?,
        mailbox: optional_text(field(value, "mailbox")?)?.map(str::to_owned),
    })
}

fn marks(value: &Val) -> Result<Marks, Fault> {
    let flag = |name| -> Result<Option<bool>, Fault> {
        optional_value(field(value, name)?)?
            .map(boolean)
            .transpose()
    };
    Ok(Marks {
        is_read: flag("is-read")?,
        is_starred: flag("is-starred")?,
        add_labels: texts(field(value, "add-labels")?)?,
        remove_labels: texts(field(value, "remove-labels")?)?,
    })
}

async fn folders(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("mailboxes", []) => capabilities
            .mail_mailboxes(invocation)
            .await
            .map(|found| Some(listed(found, show::mailbox))),
        ("create-mailbox", [name]) => capabilities
            .create_mail_mailbox(invocation, text(name)?)
            .await
            .map(|made| Some(show::mailbox(made))),
        ("rename-mailbox", [id, name]) => capabilities
            .rename_mail_mailbox(invocation, text(id)?, text(name)?)
            .await
            .map(|()| None),
        ("delete-mailbox", [id]) => capabilities
            .delete_mail_mailbox(invocation, text(id)?)
            .await
            .map(|()| None),
        ("labels", []) => capabilities
            .mail_labels(invocation)
            .await
            .map(|found| Some(listed(found, string))),
        _ => return Err(malformed()),
    }
    .map_err(fault)
}

async fn organize(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    match (function, args) {
        ("mark", [wanted, changes]) => {
            capabilities
                .mark_mail(invocation, &selection(wanted)?, &marks(changes)?)
                .await
        }
        ("move-to", [wanted, mailbox]) => {
            capabilities
                .move_mail(invocation, &selection(wanted)?, text(mailbox)?)
                .await
        }
        ("remove", [wanted]) => {
            capabilities
                .delete_mail(invocation, &selection(wanted)?)
                .await
        }
        _ => return folders(capabilities, invocation, function, args).await,
    }
    .map(|()| None)
    .map_err(fault)
}

pub(crate) async fn call(
    capabilities: &Capabilities,
    invocation: &Invocation,
    call: &mut CallBlobs,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let answered = match (function, args) {
        ("threads", [wanted, after, limit]) => capabilities
            .mail_threads(
                invocation,
                &query(wanted)?,
                optional_text(after)?,
                amount(limit)?,
            )
            .await
            .map(|page| {
                record(vec![
                    ("items", listed(page.items, show::thread)),
                    ("next", optional(page.next.map(string))),
                ])
            }),
        ("thread-headers", [threads]) => capabilities
            .mail_headers(invocation, &texts(threads)?)
            .await
            .map(|found| listed(found, show::header)),
        ("messages", [ids]) => capabilities
            .mail_messages(invocation, &texts(ids)?)
            .await
            .map(|found| listed(found, show::message)),
        ("display", [message]) => capabilities
            .mail_display(invocation, text(message)?, None)
            .await
            .map(show::display),
        ("open-part", [message, index]) => capabilities
            .open_mail_part(invocation, text(message)?, amount(index)?, call)
            .await
            .map(crate::blobs::shown),
        ("source", [message]) => capabilities
            .mail_source(invocation, text(message)?, call)
            .await
            .map(crate::blobs::shown),
        ("recent-people", [needle, limit]) => capabilities
            .mail_recent_people(invocation, text(needle)?, amount(limit)?)
            .await
            .map(|found| listed(found, show::address)),
        ("changes-since", [token, limit]) => capabilities
            .mail_changes(invocation, optional_text(token)?, amount(limit)?)
            .await
            .map(show::changes),
        _ => return organize(capabilities, invocation, function, args).await,
    };
    answered.map(Some).map_err(fault)
}
