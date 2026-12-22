use super::checks::{check_patch, check_rules};
use super::finish::finish;
use super::model::{EventFields, EventPatch, ParticipationStatus, RecurrenceRule, Scope};
use super::read::view;
use super::schedule::attendee_guard;
use super::scope::{self, Edit};
use super::service::{Calendars, Changed, Update, changed, now, put_op};
use super::time::{When, parse_local};
use super::write;
use crate::collections::{Action, Kind, Object, Op, Target};
use crate::files::Condition;
use crate::secret::random_token;
use crate::{Error, Result};
use acloud_ical::{Item, Node, Prop};

impl Calendars {
    pub async fn create(
        &self,
        user: i64,
        calendar: &str,
        fields: &EventFields,
        rules: &[RecurrenceRule],
    ) -> Result<Changed> {
        let target = self.target(user, calendar).await?;
        target.require_write()?;
        let patch = write::full_patch(fields);
        check_patch(&patch)?;
        check_rules(rules)?;
        let uid = random_token(32).to_lowercase();
        let start = When::build(
            parse_local(&fields.start)?,
            fields.time_zone.as_deref(),
            fields.show_without_time,
        );
        let mut event = Node::new("VEVENT");
        event.push(Prop::new("UID", &[], &uid));
        event.push(Prop::new("SEQUENCE", &[], "0"));
        event.push(start.prop("DTSTART"));
        write::apply(&mut event, &patch)?;
        for rule in rules {
            event.push(Prop::new(
                "RRULE",
                &[],
                &super::rrule::format(rule, &start)?,
            ));
        }
        scope::stamp(&mut event, now());
        let mut root = Node::new("VCALENDAR");
        root.push(Prop::new("VERSION", &[], "2.0"));
        root.push(Prop::new("PRODID", &[], "-//a.cloud//Calendar//EN"));
        root.items.push(Item::Node(event));
        let op = put_op(
            &target.uri,
            &format!("{uid}.ics"),
            finish(root),
            Condition::MustNotExist,
        );
        self.commit(user, &target, &[op], &[None], true).await
    }

    async fn commit(
        &self,
        user: i64,
        target: &Target,
        ops: &[Op],
        olds: &[Option<String>],
        schedule: bool,
    ) -> Result<Changed> {
        let owner = self.user_by_id(target.owner).await?;
        let mut scheduled = Vec::with_capacity(ops.len());
        let mut prepared_all = Vec::new();
        for (index, op) in ops.iter().enumerate() {
            let mut op = op.clone();
            if schedule {
                let old = olds.get(index).and_then(Option::as_deref);
                let new = match &op.action {
                    Action::Put { data, .. } => Some(data.clone()),
                    Action::Remove { .. } => None,
                };
                let prepared = self.prepare(&owner, old, new.as_deref()).await?;
                if let (Action::Put { data, .. }, Some(text)) = (&mut op.action, &prepared.text) {
                    data.clone_from(text);
                }
                prepared_all.push(prepared);
            }
            scheduled.push(op);
        }
        let batch = self
            .collections
            .apply(user, target.owner, Kind::Calendar, &scheduled)
            .await?;
        let mut result = changed(batch, target.owner_name.as_deref())?;
        for prepared in &prepared_all {
            self.deliver(prepared).await;
            result
                .not_notified
                .extend(prepared.not_notified.iter().cloned());
        }
        result.not_notified.sort();
        result.not_notified.dedup();
        Ok(result)
    }

    async fn guard_attendee(
        &self,
        owner: i64,
        root: &Node,
        fields: &EventFields,
        change: &Update<'_>,
    ) -> Result<()> {
        let user = self.user_by_id(owner).await?;
        attendee_guard(&user, root, fields, change.patch, change.rules.is_some())
    }

    pub async fn rsvp(
        &self,
        user: i64,
        calendar: &str,
        uid: &str,
        status: ParticipationStatus,
    ) -> Result<Changed> {
        if matches!(
            status,
            ParticipationStatus::NeedsAction | ParticipationStatus::Delegated
        ) {
            return Err(Error::invalid(
                "status",
                "answer accepted, declined or tentative",
            ));
        }
        let target = self.target(user, calendar).await?;
        let current = self.event(user, calendar, uid).await?;
        let owner = self.user_by_id(target.owner).await?;
        let keys = super::schedule::keys_of_user(&owner);
        let mut people = current.fields.participants.clone();
        let own = people
            .iter_mut()
            .find(|(address, _)| super::schedule::is_one_of(address, &keys))
            .map(|(_, person)| person)
            .ok_or_else(|| Error::invalid("participants", "you are not invited to this event"))?;
        if own.roles.contains(&super::model::ParticipantRole::Owner) {
            return Err(Error::invalid("participants", "you organise this event"));
        }
        own.participation_status = status;
        let patch = EventPatch {
            participants: Some(people),
            ..EventPatch::default()
        };
        let update = Update {
            scope: Scope::All,
            recurrence_id: None,
            patch: &patch,
            rules: None,
            move_to: None,
            expected_sequence: current.sequence,
        };
        self.update(user, calendar, uid, update).await
    }

    pub async fn undo(&self, user: i64, token: &str) -> Result<Changed> {
        let batch = self.collections.undo(user, token).await?;
        let owner_name = if batch.owner_id == user {
            None
        } else {
            Some(self.collections.username_of(batch.owner_id).await?)
        };
        changed(batch, owner_name.as_deref())
    }

    pub async fn update(
        &self,
        user: i64,
        calendar: &str,
        uid: &str,
        change: Update<'_>,
    ) -> Result<Changed> {
        check_patch(change.patch)?;
        check_rules(change.rules.unwrap_or_default())?;
        let target = self.target(user, calendar).await?;
        target.require_write()?;
        let (object, root) = self.load(&target, uid, true).await?;
        let current = view(&root, calendar)?;
        if current.sequence != change.expected_sequence {
            return Err(Error::Changed);
        }
        self.guard_attendee(target.owner, &root, &current.fields, &change)
            .await?;
        let old_text = object.data.clone();
        let new_uid = random_token(32).to_lowercase();
        let edit = Edit {
            scope: change.scope,
            recurrence_id: change.recurrence_id,
            patch: change.patch,
            rules: change.rules,
        };
        let outcome = scope::apply(root, &edit, &new_uid, now())?;
        let destination = self
            .destination(user, &target, calendar, change.move_to)
            .await?;
        let Some(head) = outcome.head else {
            return Err(Error::NotFound);
        };
        let is_move = destination != target.uri;
        let ops = update_ops(
            &target,
            &destination,
            &object,
            finish(head),
            outcome.tail.map(|tail| (new_uid.as_str(), finish(tail))),
        );
        let olds = vec![Some(old_text), None];
        self.commit(user, &target, &ops, &olds, !is_move).await
    }

    async fn destination(
        &self,
        user: i64,
        target: &Target,
        calendar: &str,
        move_to: Option<&str>,
    ) -> Result<String> {
        let Some(home) = move_to.filter(|home| *home != calendar) else {
            return Ok(target.uri.clone());
        };
        let other = self.target(user, home).await?;
        other.require_write()?;
        if other.owner != target.owner {
            return Err(Error::Forbidden);
        }
        Ok(other.uri)
    }

    pub async fn delete(
        &self,
        user: i64,
        calendar: &str,
        uid: &str,
        scope: Scope,
        recurrence_id: Option<&str>,
        expected: Option<i64>,
    ) -> Result<Changed> {
        let target = self.target(user, calendar).await?;
        target.require_write()?;
        let (object, root) = self.load(&target, uid, true).await?;
        if expected.is_some_and(|sequence| {
            sequence != view(&root, calendar).map_or(-1, |found| found.sequence)
        }) {
            return Err(Error::Changed);
        }
        let old_text = object.data.clone();
        let op = match scope::remove(root, scope, recurrence_id, now())? {
            Some(head) => put_op(
                &target.uri,
                &object.uri,
                finish(head),
                Condition::EtagIs(object.etag),
            ),
            None => Op {
                calendar: target.uri.clone(),
                uri: object.uri,
                action: Action::Remove {
                    if_match: Some(object.etag),
                },
            },
        };
        self.commit(user, &target, &[op], &[Some(old_text)], true)
            .await
    }
}

fn update_ops(
    target: &Target,
    destination: &str,
    object: &Object,
    head: String,
    tail: Option<(&str, String)>,
) -> Vec<Op> {
    let mut ops = Vec::new();
    if destination == target.uri {
        ops.push(put_op(
            &target.uri,
            &object.uri,
            head,
            Condition::EtagIs(object.etag.clone()),
        ));
    } else {
        ops.push(Op {
            calendar: target.uri.clone(),
            uri: object.uri.clone(),
            action: Action::Remove {
                if_match: Some(object.etag.clone()),
            },
        });
        ops.push(put_op(
            destination,
            &object.uri,
            head,
            Condition::MustNotExist,
        ));
    }
    if let Some((new_uid, text)) = tail {
        ops.push(put_op(
            destination,
            &format!("{new_uid}.ics"),
            text,
            Condition::MustNotExist,
        ));
    }
    ops
}
