use super::address::{attendees, is_one_of, key_of, keys_of_user, organizer};
use crate::calendar::model::{EventFields, EventPatch};
use crate::calendar::read::master;
use crate::users::User;
use crate::{Error, Result};
use acloud_ical::Node;

fn forbidden() -> Error {
    Error::Forbidden
}

pub fn attendee_guard(
    owner: &User,
    root: &Node,
    fields: &EventFields,
    patch: &EventPatch,
    rules_given: bool,
) -> Result<()> {
    let Ok(head) = master(root) else {
        return Ok(());
    };
    let my_keys = keys_of_user(owner);
    let Some(boss) = organizer(head).and_then(|prop| key_of(&prop.value)) else {
        return Ok(());
    };
    let is_attendee =
        attendees(head).any(|prop| key_of(&prop.value).is_some_and(|key| my_keys.contains(&key)));
    if my_keys.contains(&boss) || !is_attendee {
        return Ok(());
    }
    let mut allowed = patch.clone();
    allowed.alerts = None;
    allowed.free_busy_status = None;
    allowed.color = None;
    if let Some(people) = allowed.participants.take() {
        let mut others = fields.participants.clone();
        let mine: Vec<String> = others
            .keys()
            .filter(|email| is_one_of(email, &my_keys))
            .cloned()
            .collect();
        let own: Vec<(String, _)> = mine
            .iter()
            .filter_map(|email| others.remove(email).map(|person| (email.clone(), person)))
            .collect();
        let mut theirs = people.clone();
        let proposed: Vec<(String, _)> = mine
            .iter()
            .filter_map(|email| theirs.remove(email).map(|person| (email.clone(), person)))
            .collect();
        let own_unchanged_but_status = own.len() == proposed.len()
            && own.iter().zip(&proposed).all(|((a, x), (b, y))| {
                a == b
                    && x.email == y.email
                    && x.name == y.name
                    && x.roles == y.roles
                    && x.kind == y.kind
            });
        if theirs != others || !own_unchanged_but_status {
            return Err(forbidden());
        }
    }
    if allowed != EventPatch::default() || rules_given {
        return Err(forbidden());
    }
    Ok(())
}
