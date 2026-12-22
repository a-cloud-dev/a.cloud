use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::checks::check_fields;
use super::model::{ContactFields, DuplicateGroup, LabeledValue};
use super::service::{Changed, Contacts, parse_card, remove_op, stamp};
use super::write;
use crate::collections::{Action, Kind, Op};
use crate::files::Condition;
use crate::{Error, Result};
use acloud_ical::card;

const MIN_PHONE_DIGITS: usize = 7;

pub(super) struct Entry {
    pub(super) uid: String,
    pub(super) uri: String,
    pub(super) fields: ContactFields,
}

fn name_key(fields: &ContactFields) -> Option<String> {
    let name: Vec<String> = fields
        .full_name
        .to_lowercase()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    (name.len() >= 2).then(|| name.join(" "))
}

fn phone_key(value: &str) -> Option<String> {
    let digits: String = value.chars().filter(char::is_ascii_digit).collect();
    (digits.len() >= MIN_PHONE_DIGITS).then(|| digits[digits.len() - MIN_PHONE_DIGITS..].to_owned())
}

fn keys(fields: &ContactFields) -> Vec<(&'static str, String)> {
    let mut found: Vec<(&'static str, String)> = Vec::new();
    found.extend(
        fields
            .emails
            .iter()
            .map(|entry| ("email", entry.value.trim().to_lowercase()))
            .filter(|(_, key)| !key.is_empty()),
    );
    found.extend(
        fields
            .phones
            .iter()
            .filter_map(|entry| phone_key(&entry.value))
            .map(|key| ("phone", key)),
    );
    found.extend(name_key(fields).map(|key| ("name", key)));
    found
}

fn find(parents: &mut [usize], mut index: usize) -> usize {
    while parents[index] != index {
        parents[index] = parents[parents[index]];
        index = parents[index];
    }
    index
}

fn longest(values: impl Iterator<Item = String>) -> String {
    values.fold(String::new(), |best, value| {
        if value.len() > best.len() {
            value
        } else {
            best
        }
    })
}

fn union_list(lists: Vec<&Vec<LabeledValue>>) -> Vec<LabeledValue> {
    let mut merged: Vec<LabeledValue> = Vec::new();
    for entry in lists.into_iter().flatten() {
        if !merged
            .iter()
            .any(|known| known.value.trim().eq_ignore_ascii_case(entry.value.trim()))
        {
            merged.push(entry.clone());
        }
    }
    merged
}

fn suggestion(group: &[&ContactFields]) -> ContactFields {
    let text = |pick: fn(&ContactFields) -> &String| {
        longest(group.iter().map(|fields| pick(fields).clone()))
    };
    let mut labels: Vec<String> = Vec::new();
    for name in group.iter().flat_map(|fields| fields.labels.iter()) {
        if !labels.contains(name) {
            labels.push(name.clone());
        }
    }
    let mut addresses: Vec<super::model::Address> = Vec::new();
    for entry in group.iter().flat_map(|fields| fields.addresses.iter()) {
        if !addresses.contains(entry) {
            addresses.push(entry.clone());
        }
    }
    ContactFields {
        full_name: text(|fields| &fields.full_name),
        prefix: text(|fields| &fields.prefix),
        given_name: text(|fields| &fields.given_name),
        middle_name: text(|fields| &fields.middle_name),
        family_name: text(|fields| &fields.family_name),
        suffix: text(|fields| &fields.suffix),
        nickname: text(|fields| &fields.nickname),
        organization: text(|fields| &fields.organization),
        job_title: text(|fields| &fields.job_title),
        emails: union_list(group.iter().map(|fields| &fields.emails).collect()),
        phones: union_list(group.iter().map(|fields| &fields.phones).collect()),
        addresses,
        urls: union_list(group.iter().map(|fields| &fields.urls).collect()),
        birthday: group.iter().find_map(|fields| fields.birthday.clone()),
        notes: group
            .iter()
            .map(|fields| fields.notes.clone())
            .filter(|note| !note.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n"),
        labels,
        dates: union_list(group.iter().map(|fields| &fields.dates).collect()),
        custom: union_list(group.iter().map(|fields| &fields.custom).collect()),
        is_favorite: group.iter().any(|fields| fields.is_favorite),
    }
}

fn photo_url(node: &acloud_ical::Node) -> Option<String> {
    card::photo(node)
        .map(|(media, bytes)| format!("data:{media};base64,{}", STANDARD.encode(bytes)))
}

impl Contacts {
    pub(super) async fn entries(&self, user: i64, book: &str) -> Result<Vec<Entry>> {
        let rows = self
            .collections
            .search(user, Kind::AddressBook, book, None)
            .await?;
        let mut entries = Vec::new();
        for object in rows {
            if let Ok(node) = parse_card(&object.data) {
                entries.push(Entry {
                    uid: object.uid.clone(),
                    uri: object.uri.clone(),
                    fields: card::fields(&node),
                });
            }
        }
        Ok(entries)
    }

    pub async fn duplicates(&self, user: i64, book: &str) -> Result<Vec<DuplicateGroup>> {
        let target = self.target(user, book).await?;
        target.require_details()?;
        let entries = self.entries(target.owner, &target.uri).await?;
        let mut parents: Vec<usize> = (0..entries.len()).collect();
        let mut seen: BTreeMap<(&'static str, String), usize> = BTreeMap::new();
        let mut reasons: Vec<Vec<&'static str>> = vec![Vec::new(); entries.len()];
        for (index, entry) in entries.iter().enumerate() {
            for key in keys(&entry.fields) {
                if let Some(&other) = seen.get(&key) {
                    let (a, b) = (find(&mut parents, index), find(&mut parents, other));
                    parents[a] = b;
                    reasons[index].push(key.0);
                    reasons[other].push(key.0);
                } else {
                    seen.insert(key, index);
                }
            }
        }
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for index in 0..entries.len() {
            let root = find(&mut parents, index);
            groups.entry(root).or_default().push(index);
        }
        let mut found = Vec::new();
        for members in groups.into_values().filter(|members| members.len() > 1) {
            let all: Vec<&'static str> = members
                .iter()
                .flat_map(|index| reasons[*index].iter().copied())
                .collect();
            let reason = ["email", "phone", "name"]
                .into_iter()
                .find(|name| all.contains(name))
                .unwrap_or("name");
            let fields: Vec<&ContactFields> = members
                .iter()
                .map(|index| &entries[*index].fields)
                .collect();
            found.push(DuplicateGroup {
                ids: members
                    .iter()
                    .map(|index| format!("{book}/{}", entries[*index].uid))
                    .collect(),
                reason: reason.to_owned(),
                suggestion: suggestion(&fields),
            });
        }
        Ok(found)
    }

    pub async fn merge(
        &self,
        user: i64,
        book: &str,
        keep: &str,
        absorb: &[String],
        fields: &ContactFields,
    ) -> Result<Changed> {
        check_fields(fields)?;
        if absorb.is_empty() || absorb.len() > 20 || absorb.iter().any(|uid| uid == keep) {
            return Err(Error::invalid("absorb", "choose 1 to 20 other contacts"));
        }
        let target = self.target(user, book).await?;
        target.require_write()?;
        let (kept, mut node) = self.load(target.owner, &target.uri, keep).await?;
        let mut patch = write::full_patch(fields);
        let mut ops = Vec::new();
        for uid in absorb {
            let (object, other) = self.load(target.owner, &target.uri, uid).await?;
            if patch.photo.is_none() && !card::has_photo(&node) {
                patch.photo = photo_url(&other).map(Some);
            }
            ops.push(remove_op(&target.uri, &object.uri, &object.etag));
        }
        write::apply(&mut node, &patch, &stamp())?;
        ops.insert(
            0,
            Op {
                calendar: target.uri.clone(),
                uri: kept.uri.clone(),
                action: Action::Put {
                    data: node.render(),
                    condition: Condition::EtagIs(kept.etag),
                },
            },
        );
        self.commit(user, &target, &ops).await
    }
}
