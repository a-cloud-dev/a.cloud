use acloud_core::capabilities::{Capabilities, Invocation, MailAction, MailRule, MailVacation};
use acloud_runtime::{Fault, Val};

use crate::convert::{
    boolean, field, listed, malformed, optional, optional_value, record, records, string, text,
};
use crate::fault;

fn rule(value: &Val) -> Result<MailRule, Fault> {
    let Val::Enum(looked_at) = field(value, "field")? else {
        return Err(malformed());
    };
    let action = match field(value, "action")? {
        Val::Variant(name, Some(target)) if name == "move-to" => {
            MailAction::Move(text(target)?.to_owned())
        }
        Val::Variant(name, None) if name == "mark-read" => MailAction::MarkRead,
        Val::Variant(name, None) if name == "star" => MailAction::Star,
        _ => return Err(malformed()),
    };
    Ok(MailRule {
        field: looked_at.clone(),
        contains: text(field(value, "contains")?)?.to_owned(),
        action,
        enabled: boolean(field(value, "enabled")?)?,
    })
}

fn shown_rule(found: MailRule) -> Val {
    let action = match found.action {
        MailAction::Move(target) => Val::Variant("move-to".into(), Some(Box::new(string(target)))),
        MailAction::MarkRead => Val::Variant("mark-read".into(), None),
        MailAction::Star => Val::Variant("star".into(), None),
    };
    record(vec![
        ("field", Val::Enum(found.field)),
        ("contains", string(found.contains)),
        ("action", action),
        ("enabled", Val::Bool(found.enabled)),
    ])
}

fn moment(value: &Val) -> Result<Option<i64>, Fault> {
    match optional_value(value)? {
        Some(Val::U64(at)) => Ok(Some(i64::try_from(*at).unwrap_or(i64::MAX))),
        Some(_) => Err(malformed()),
        None => Ok(None),
    }
}

fn vacation(value: &Val) -> Result<MailVacation, Fault> {
    Ok(MailVacation {
        enabled: boolean(field(value, "enabled")?)?,
        subject: text(field(value, "subject")?)?.to_owned(),
        text: text(field(value, "text")?)?.to_owned(),
        start: moment(field(value, "start")?)?,
        end: moment(field(value, "end")?)?,
    })
}

fn shown_vacation(found: MailVacation) -> Val {
    let time = |at: i64| Val::U64(u64::try_from(at).unwrap_or_default());
    record(vec![
        ("enabled", Val::Bool(found.enabled)),
        ("subject", string(found.subject)),
        ("text", string(found.text)),
        ("start", optional(found.start.map(time))),
        ("end", optional(found.end.map(time))),
    ])
}

pub(crate) async fn call(
    capabilities: &Capabilities,
    invocation: &Invocation,
    function: &str,
    args: &[Val],
) -> Result<Option<Val>, Fault> {
    let answered = match (function, args) {
        ("get-rules", []) => capabilities
            .mail_rules(invocation)
            .await
            .map(|found| Some(listed(found, shown_rule))),
        ("set-rules", [rules]) => capabilities
            .set_mail_rules(invocation, &records(rules, rule)?)
            .await
            .map(|()| None),
        ("get-vacation", []) => capabilities
            .mail_vacation(invocation)
            .await
            .map(|found| Some(shown_vacation(found))),
        ("set-vacation", [wanted]) => capabilities
            .set_mail_vacation(invocation, &vacation(wanted)?)
            .await
            .map(|()| None),
        ("get-signature", []) => capabilities
            .mail_signature(invocation)
            .await
            .map(|found| Some(string(found))),
        ("set-signature", [signature]) => capabilities
            .set_mail_signature(invocation, text(signature)?)
            .await
            .map(|()| None),
        _ => return Err(malformed()),
    };
    answered.map_err(fault)
}
