use super::address::{attendees, key_of, keys_of_user, organizer, plain};
use super::compare::{
    ANSWERS, attendee_keys, material, own_status, set_attendee_params, significant,
};
use super::{Delivery, Prepared};
use crate::Result;
use crate::calendar::read::{events, master};
use crate::calendar::service::Calendars;
use crate::users::User;
use acloud_ical::{Item, Node};

const MAX_DELIVERIES: usize = 100;
impl Calendars {
    pub async fn prepare(
        &self,
        owner: &User,
        old: Option<&str>,
        new: Option<&str>,
    ) -> Result<Prepared> {
        let pass = || Prepared {
            text: new.map(str::to_owned),
            deliveries: Vec::new(),
            not_notified: Vec::new(),
        };
        let old_root = old.and_then(|text| acloud_ical::parse(text).ok());
        let new_root = new.and_then(|text| acloud_ical::parse(text).ok());
        let Some(reference) = new_root.as_ref().or(old_root.as_ref()) else {
            return Ok(pass());
        };
        let Ok(head) = master(reference) else {
            return Ok(pass());
        };
        let Some(boss) = organizer(head) else {
            return Ok(pass());
        };
        let my_keys = keys_of_user(owner);
        let boss_key = key_of(&boss.value);
        if boss_key.as_ref().is_some_and(|key| my_keys.contains(key)) {
            return self
                .as_organizer(owner, &my_keys, old, old_root, new_root)
                .await;
        }
        let attends = events(reference).any(|event| {
            attendees(event)
                .any(|prop| key_of(&prop.value).is_some_and(|key| my_keys.contains(&key)))
        });
        if attends {
            return self
                .as_attendee(owner, &my_keys, boss.value.clone(), old_root, new_root, new)
                .await;
        }
        Ok(pass())
    }

    async fn as_organizer(
        &self,
        owner: &User,
        my_keys: &[String],
        old: Option<&str>,
        old_root: Option<Node>,
        new_root: Option<Node>,
    ) -> Result<Prepared> {
        let uid = old_root
            .as_ref()
            .or(new_root.as_ref())
            .and_then(|root| master(root).ok())
            .and_then(|head| head.text("UID"))
            .unwrap_or_default();
        let before = old_root.as_ref().zip(old);
        let Some(mut root) = new_root else {
            return self.cancel_all(owner, my_keys, before, &uid).await;
        };
        let changed = old_root
            .as_ref()
            .is_some_and(|earlier| material(earlier) != material(&root));
        let current = attendee_keys(&root, my_keys);
        let (statuses, outside) = self.classify(owner, &current).await?;
        set_attendee_params(&mut root, my_keys, changed, &statuses);
        let text = root.render();
        let mut prepared = Prepared {
            text: Some(text.clone()),
            deliveries: Vec::new(),
            not_notified: outside,
        };
        let is_changed = old_root
            .as_ref()
            .is_none_or(|earlier| significant(earlier) != significant(&root));
        let known: Vec<String> = old_root
            .as_ref()
            .map(|earlier| {
                attendee_keys(earlier, my_keys)
                    .into_iter()
                    .map(|(key, _, _)| key)
                    .collect()
            })
            .unwrap_or_default();
        for (key, _, skipped) in &current {
            let Some(user) = (if *skipped {
                None
            } else {
                self.user_for_key(key).await?
            }) else {
                continue;
            };
            if user.id != owner.id && (is_changed || !known.contains(key)) {
                prepared.deliveries.push(Delivery::Request {
                    to: user.id,
                    uid: uid.clone(),
                    data: text.clone(),
                    is_new: !known.contains(key),
                    who: owner.display_name.clone(),
                });
            }
        }
        self.removals(owner, my_keys, &current, before, &uid, &mut prepared)
            .await?;
        prepared.deliveries.truncate(MAX_DELIVERIES);
        Ok(prepared)
    }

    async fn cancel_all(
        &self,
        owner: &User,
        my_keys: &[String],
        before: Option<(&Node, &str)>,
        uid: &str,
    ) -> Result<Prepared> {
        let mut prepared = Prepared {
            text: None,
            deliveries: Vec::new(),
            not_notified: Vec::new(),
        };
        if let Some((root, old)) = before {
            for (key, _, skipped) in attendee_keys(root, my_keys) {
                if let (false, Some(user)) = (skipped, self.user_for_key(&key).await?)
                    && user.id != owner.id
                {
                    prepared.deliveries.push(Delivery::Cancel {
                        to: user.id,
                        uid: uid.to_owned(),
                        data: old.to_owned(),
                        who: owner.display_name.clone(),
                    });
                }
            }
        }
        Ok(prepared)
    }

    async fn classify(
        &self,
        owner: &User,
        current: &[(String, String, bool)],
    ) -> Result<(Vec<(String, bool)>, Vec<String>)> {
        let (mut statuses, mut outside) = (Vec::new(), Vec::new());
        for (key, address, skipped) in current {
            if *skipped {
                continue;
            }
            match self.user_for_key(key).await? {
                Some(user) if user.id != owner.id => statuses.push((key.clone(), true)),
                Some(_) => {}
                None => {
                    statuses.push((key.clone(), false));
                    outside.push(plain(address).to_lowercase());
                }
            }
        }
        Ok((statuses, outside))
    }

    async fn removals(
        &self,
        owner: &User,
        my_keys: &[String],
        current: &[(String, String, bool)],
        before: Option<(&Node, &str)>,
        uid: &str,
        prepared: &mut Prepared,
    ) -> Result<()> {
        let Some((root, old)) = before else {
            return Ok(());
        };
        for (key, _, skipped) in attendee_keys(root, my_keys) {
            if skipped || current.iter().any(|(known, _, _)| *known == key) {
                continue;
            }
            if let Some(user) = self
                .user_for_key(&key)
                .await?
                .filter(|user| user.id != owner.id)
            {
                prepared.deliveries.push(Delivery::Cancel {
                    to: user.id,
                    uid: uid.to_owned(),
                    data: old.to_owned(),
                    who: owner.display_name.clone(),
                });
            }
        }
        Ok(())
    }

    async fn as_attendee(
        &self,
        owner: &User,
        my_keys: &[String],
        organizer_address: String,
        old_root: Option<Node>,
        new_root: Option<Node>,
        new: Option<&str>,
    ) -> Result<Prepared> {
        let mut prepared = Prepared {
            text: new.map(str::to_owned),
            deliveries: Vec::new(),
            not_notified: Vec::new(),
        };
        let before = old_root.as_ref().and_then(|root| own_status(root, my_keys));
        let after = match &new_root {
            Some(root) => own_status(root, my_keys),
            None => Some("DECLINED".to_owned()),
        };
        let uid = old_root
            .as_ref()
            .or(new_root.as_ref())
            .and_then(|root| master(root).ok())
            .and_then(|head| head.text("UID"))
            .unwrap_or_default();
        let title = old_root
            .as_ref()
            .or(new_root.as_ref())
            .and_then(|root| master(root).ok())
            .and_then(|head| head.text("SUMMARY"))
            .unwrap_or_default();
        let day = old_root
            .as_ref()
            .or(new_root.as_ref())
            .and_then(|root| master(root).ok())
            .and_then(super::day_of);
        let Some(status) = after.filter(|status| {
            ANSWERS.contains(&status.as_str()) && before.as_deref() != Some(status.as_str())
        }) else {
            return Ok(prepared);
        };
        let target = match key_of(&organizer_address) {
            Some(key) => self.user_for_key(&key).await?,
            None => None,
        };
        match target {
            Some(boss) if boss.id != owner.id => prepared.deliveries.push(Delivery::Reply {
                organizer: boss.id,
                from_keys: my_keys.to_vec(),
                uid,
                status,
                title,
                day,
                who: owner.display_name.clone(),
            }),
            Some(_) => {}
            None => prepared
                .not_notified
                .push(plain(&organizer_address).to_lowercase()),
        }
        Ok(prepared)
    }
}

pub(super) fn strip_personal(root: &mut Node) {
    for node in root.nodes_mut().filter(|node| node.name == "VEVENT") {
        node.items
            .retain(|item| !matches!(item, Item::Node(child) if child.name == "VALARM"));
        node.map_props(|prop| {
            if matches!(prop.name.as_str(), "ATTENDEE" | "ORGANIZER")
                && (prop.param("SCHEDULE-STATUS").is_some()
                    || prop.param("X-ACLOUD-NOT-NOTIFIED").is_some())
            {
                Some(
                    prop.clone()
                        .without_param("SCHEDULE-STATUS")
                        .without_param("X-ACLOUD-NOT-NOTIFIED"),
                )
            } else {
                None
            }
        });
    }
}
