use acloud_base::Error;
use acloud_core::files::Entry;
use acloud_core::locks::Probe;
use acloud_core::properties::{DeadProperty, PropertyChange};
use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;

use crate::date::parse_http_date;
use crate::error::DavError;
use crate::locks::check_if_entry;
use crate::meta::sanitize_mtime;
use crate::props::{Column, Known, NS_DAV, Prop, is_reserved_namespace};
use crate::resolve::entry_at;
use crate::state::Call;
use crate::xml::request::{Patch, proppatch, read_xml};
use crate::xml::write::escape_into;

const MIN_MTIME: i64 = 24 * 60 * 60;
const OK: u16 = 200;
const NO_CONTENT: u16 = 204;
const FORBIDDEN: u16 = 403;
const FAILED_DEPENDENCY: u16 = 424;
const INSUFFICIENT_STORAGE: u16 = 507;
const STATUS_ORDER: [u16; 5] = [
    OK,
    NO_CONTENT,
    FORBIDDEN,
    FAILED_DEPENDENCY,
    INSUFFICIENT_STORAGE,
];

#[derive(Clone, PartialEq, Eq)]
enum Action {
    Nothing,
    Star(bool),
    Touch(i64),
    Dead(PropertyChange),
}

struct Outcome {
    prop: Prop,
    status: u16,
    action: Action,
}

fn refused(prop: &Prop) -> Outcome {
    Outcome {
        prop: prop.clone(),
        status: FORBIDDEN,
        action: Action::Nothing,
    }
}

fn accepted(prop: &Prop, status: u16, action: Action) -> Outcome {
    Outcome {
        prop: prop.clone(),
        status,
        action,
    }
}

fn is_last_modified(prop: &Prop) -> bool {
    prop.is(Known::LastModified)
        || matches!(prop, Prop::Unknown { ns, name } if ns == NS_DAV && name == "lastmodified")
}

fn parse_mtime(value: &str) -> Option<i64> {
    sanitize_mtime(value)
        .ok()
        .or_else(|| parse_http_date(value).filter(|seconds| *seconds > MIN_MTIME))
}

fn is_storable(prop: &Prop) -> bool {
    matches!(prop, Prop::Unknown { ns, .. } if !is_reserved_namespace(ns))
}

fn judge_set(prop: &Prop, text: &str, xml: &str) -> Outcome {
    if prop.is(Known::Favorite) {
        return accepted(prop, OK, Action::Star(matches!(text, "1" | "true")));
    }
    if is_last_modified(prop) {
        return match parse_mtime(text) {
            Some(seconds) => accepted(prop, OK, Action::Touch(seconds)),
            None => refused(prop),
        };
    }
    match prop {
        Prop::Unknown { ns, name } if is_storable(prop) => {
            let property = DeadProperty {
                namespace: ns.clone(),
                name: name.clone(),
                value: xml.to_owned(),
            };
            accepted(prop, OK, Action::Dead(PropertyChange::Set(property)))
        }
        _ => refused(prop),
    }
}

fn judge_remove(prop: &Prop) -> Outcome {
    if prop.is(Known::Favorite) {
        return accepted(prop, NO_CONTENT, Action::Star(false));
    }
    match prop {
        Prop::Unknown { ns, name } if is_storable(prop) => {
            let change = PropertyChange::Remove {
                namespace: ns.clone(),
                name: name.clone(),
            };
            accepted(prop, OK, Action::Dead(change))
        }
        _ => refused(prop),
    }
}

fn judge(patch: &Patch) -> Outcome {
    match patch {
        Patch::Set { prop, text, xml } => judge_set(prop, text, xml),
        Patch::Remove(prop) => judge_remove(prop),
    }
}

fn judge_all(patches: &[Patch]) -> Vec<Outcome> {
    let mut outcomes: Vec<Outcome> = patches.iter().map(judge).collect();
    if outcomes.iter().any(|outcome| outcome.status == FORBIDDEN) {
        void_all_but_refused(&mut outcomes, FAILED_DEPENDENCY);
    }
    outcomes
}

fn void_all_but_refused(outcomes: &mut [Outcome], status: u16) {
    for outcome in outcomes {
        if outcome.status != FORBIDDEN {
            outcome.status = status;
            outcome.action = Action::Nothing;
        }
    }
}

fn exceed_limits(outcomes: &mut [Outcome]) {
    for outcome in outcomes {
        let is_dead = matches!(outcome.action, Action::Dead(_));
        outcome.status = if is_dead {
            INSUFFICIENT_STORAGE
        } else {
            FAILED_DEPENDENCY
        };
        outcome.action = Action::Nothing;
    }
}

fn status_text(status: u16) -> &'static str {
    match status {
        OK => "200 OK",
        NO_CONTENT => "204 No Content",
        FORBIDDEN => "403 Forbidden",
        INSUFFICIENT_STORAGE => "507 Insufficient Storage",
        _ => "424 Failed Dependency",
    }
}

fn render(href: &str, outcomes: &[Outcome]) -> String {
    let mut out = String::with_capacity(512);
    out.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<d:multistatus xmlns:d=\"DAV:\" xmlns:s=\"http://sabredav.org/ns\" xmlns:oc=\"http://owncloud.org/ns\" xmlns:nc=\"http://nextcloud.org/ns\"><d:response><d:href>");
    escape_into(&mut out, href);
    out.push_str("</d:href>");
    for status in STATUS_ORDER {
        let group: Vec<&Outcome> = outcomes
            .iter()
            .filter(|outcome| outcome.status == status)
            .collect();
        if group.is_empty() {
            continue;
        }
        out.push_str("<d:propstat><d:prop>");
        for outcome in group {
            out.push_str(&Column::new(&outcome.prop).empty);
        }
        out.push_str("</d:prop><d:status>HTTP/1.1 ");
        out.push_str(status_text(status));
        out.push_str("</d:status></d:propstat>");
    }
    out.push_str("</d:response></d:multistatus>");
    out
}

async fn apply(call: &Call, entry: &Entry, outcomes: &mut [Outcome]) -> Result<(), DavError> {
    let dead: Vec<PropertyChange> = outcomes
        .iter()
        .filter_map(|outcome| match &outcome.action {
            Action::Dead(change) => Some(change.clone()),
            _ => None,
        })
        .collect();
    if !dead.is_empty() {
        call.cloud()
            .locks
            .require_free(
                call.user_id(),
                &call.holder(),
                &[Probe::node(entry.node.id)],
            )
            .await?;
        match call
            .cloud()
            .properties
            .apply(call.user_id(), entry.node.id, &dead)
            .await
        {
            Ok(()) => {}
            Err(Error::QuotaExceeded) => {
                exceed_limits(outcomes);
                return Ok(());
            }
            Err(error) => return Err(error.into()),
        }
    }
    let files = call.files();
    for outcome in outcomes.iter() {
        match outcome.action {
            Action::Star(is_starred) => {
                files
                    .set_starred(call.user_id(), entry.node.id, is_starred)
                    .await?;
            }
            Action::Touch(seconds) => {
                files
                    .set_mtime(call.user_id(), entry.node.id, seconds)
                    .await?;
            }
            Action::Nothing | Action::Dead(_) => {}
        }
    }
    Ok(())
}

pub(crate) async fn handle(call: Call, body: Body) -> Result<Response, DavError> {
    let xml = read_xml(call.headers(), body).await?;
    let patches = proppatch(xml.as_ref())?;
    let entry = entry_at(&call, &call.route.segments).await?;
    check_if_entry(&call, &entry.node.etag).await?;
    let mut outcomes = judge_all(&patches);
    let mut href = call.route.href();
    if !entry.node.is_dir {
        href.pop();
    }
    apply(&call, &entry, &mut outcomes).await?;
    let mut response = Response::new(Body::from(render(&href, &outcomes)));
    *response.status_mut() = StatusCode::MULTI_STATUS;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/xml; charset=utf-8"),
    );
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn favorite() -> Prop {
        Prop::Known(Known::Favorite)
    }

    fn set(prop: Prop, text: &str) -> Patch {
        Patch::Set {
            prop,
            text: text.to_owned(),
            xml: text.to_owned(),
        }
    }

    #[test]
    fn favorite_set_and_remove_succeed() {
        let outcomes = judge_all(&[set(favorite(), "1"), Patch::Remove(favorite())]);
        assert_eq!(outcomes[0].status, OK);
        assert!(outcomes[0].action == Action::Star(true));
        assert_eq!(outcomes[1].status, NO_CONTENT);
        assert!(outcomes[1].action == Action::Star(false));
    }

    #[test]
    fn lastmodified_accepts_epochs_and_http_dates_only() {
        let touch = |value: &str| judge(&set(Prop::from_name(NS_DAV, "lastmodified"), value));
        assert!(touch("1700000000").action == Action::Touch(1_700_000_000));
        assert!(touch("Mon, 02 Jan 2006 15:04:05 GMT").action == Action::Touch(1_136_214_245));
        assert_eq!(touch("yesterday").status, FORBIDDEN);
        assert_eq!(touch("5").status, FORBIDDEN);
        assert_eq!(
            judge(&Patch::Remove(Prop::Known(Known::LastModified))).status,
            FORBIDDEN
        );
    }

    #[test]
    fn foreign_properties_are_stored_and_reserved_ones_are_not() {
        let custom = Prop::from_name("urn:schemas-microsoft-com:", "Win32CreationTime");
        let stored = judge(&set(custom, "Mon"));
        assert_eq!(stored.status, OK);
        assert!(matches!(
            stored.action,
            Action::Dead(PropertyChange::Set(_))
        ));
        let nameless = judge(&set(Prop::from_name("", "plain"), "x"));
        assert_eq!(nameless.status, OK);
        let reserved = judge(&set(
            Prop::from_name("http://owncloud.org/ns", "made-up"),
            "x",
        ));
        assert_eq!(reserved.status, FORBIDDEN);
        assert_eq!(
            judge(&set(Prop::from_name(NS_DAV, "made-up"), "x")).status,
            FORBIDDEN
        );
        assert!(matches!(
            judge(&Patch::Remove(Prop::from_name("urn:x", "y"))).action,
            Action::Dead(PropertyChange::Remove { .. })
        ));
    }

    #[test]
    fn one_forbidden_property_voids_the_rest() {
        let outcomes = judge_all(&[
            set(favorite(), "1"),
            set(Prop::Known(Known::DisplayName), "x"),
        ]);
        assert_eq!(outcomes[0].status, FAILED_DEPENDENCY);
        assert!(outcomes[0].action == Action::Nothing);
        assert_eq!(outcomes[1].status, FORBIDDEN);
        let xml = render("/a/", &outcomes);
        assert!(xml.contains("<oc:favorite/></d:prop><d:status>HTTP/1.1 424 Failed Dependency"));
        assert!(xml.contains("<d:displayname/></d:prop><d:status>HTTP/1.1 403 Forbidden"));
    }

    #[test]
    fn exceeding_limits_marks_stored_properties_507_and_the_rest_424() {
        let mut outcomes = judge_all(&[
            set(favorite(), "1"),
            set(Prop::from_name("urn:x", "y"), "v"),
        ]);
        exceed_limits(&mut outcomes);
        assert_eq!(outcomes[0].status, FAILED_DEPENDENCY);
        assert_eq!(outcomes[1].status, INSUFFICIENT_STORAGE);
        assert!(render("/a", &outcomes).contains("507 Insufficient Storage"));
    }
}
