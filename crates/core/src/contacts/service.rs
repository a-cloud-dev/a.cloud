use chrono::Utc;

use super::checks::{check_fields, check_patch};
use super::model::{ContactFields, ContactPatch, ContactSummary, ContactView, LabelCount};
use super::views;
use super::write;
use crate::collections::{Action, Batch, Collections, Done, Kind, Object, Op, Target, home_uri};
use crate::files::Condition;
use crate::secret::random_token;
use crate::{Error, Result};
use acloud_ical::Node;
use acloud_ical::card;

pub const MAX_PAGE: usize = 500;

#[derive(Clone)]
pub struct Contacts {
    pub(super) collections: Collections,
}

#[derive(Clone, Debug)]
pub struct Change {
    pub id: String,
    pub after: Option<ContactView>,
}

#[derive(Clone, Debug)]
pub struct Changed {
    pub change_id: String,
    pub changes: Vec<Change>,
}

#[derive(Clone, Debug)]
pub struct Listing {
    pub contacts: Vec<ContactSummary>,
    pub labels: Vec<LabelCount>,
    pub total: i64,
    pub is_truncated: bool,
}

pub fn stamp() -> String {
    Utc::now().format("%Y%m%dT%H%M%SZ").to_string()
}

pub(super) fn parse_card(data: &str) -> Result<Node> {
    Ok(acloud_ical::parse_root(data, "VCARD")?)
}

fn put_op(book: &str, uri: &str, data: String, condition: Condition) -> Op {
    Op {
        calendar: book.to_owned(),
        uri: uri.to_owned(),
        action: Action::Put { data, condition },
    }
}

pub(super) fn remove_op(book: &str, uri: &str, etag: &str) -> Op {
    Op {
        calendar: book.to_owned(),
        uri: uri.to_owned(),
        action: Action::Remove {
            if_match: Some(etag.to_owned()),
        },
    }
}

fn change_of(done: &Done, owner_name: Option<&str>) -> Result<Change> {
    let home = owner_name.map_or_else(
        || done.calendar.clone(),
        |name| home_uri(&done.calendar, name),
    );
    match &done.after {
        Some(object) => {
            let view = views::view(&parse_card(&object.data)?, &home, &object.etag);
            Ok(Change {
                id: view.id.clone(),
                after: Some(view),
            })
        }
        None => {
            let node = parse_card(done.before.as_deref().unwrap_or_default())?;
            Ok(Change {
                id: views::view(&node, &home, "").id,
                after: None,
            })
        }
    }
}

pub(super) fn changed(batch: Batch, owner_name: Option<&str>) -> Result<Changed> {
    let mut changes: Vec<Change> = Vec::new();
    for done in &batch.done {
        let change = change_of(done, owner_name)?;
        match changes.iter_mut().find(|found| found.id == change.id) {
            Some(existing) => *existing = change,
            None => changes.push(change),
        }
    }
    Ok(Changed {
        change_id: batch.token,
        changes,
    })
}

impl Contacts {
    pub const fn new(collections: Collections) -> Self {
        Self { collections }
    }

    pub(super) async fn load(&self, user: i64, book: &str, uid: &str) -> Result<(Object, Node)> {
        let object = self
            .collections
            .object_by_uid(user, Kind::AddressBook, book, uid)
            .await?;
        let node = parse_card(&object.data)?;
        Ok((object, node))
    }

    pub async fn contact(&self, user: i64, book: &str, uid: &str) -> Result<ContactView> {
        let target = self.target(user, book).await?;
        target.require_details()?;
        let (object, node) = self.load(target.owner, &target.uri, uid).await?;
        Ok(views::view(&node, book, &object.etag))
    }

    pub async fn photo(&self, user: i64, book: &str, uid: &str) -> Result<(String, Vec<u8>)> {
        let target = self.target(user, book).await?;
        target.require_details()?;
        let (_, node) = self.load(target.owner, &target.uri, uid).await?;
        card::photo(&node).ok_or(Error::NotFound)
    }

    pub async fn list(
        &self,
        user: i64,
        book: Option<&str>,
        query: Option<&str>,
        label: Option<&str>,
        offset: usize,
        limit: usize,
    ) -> Result<Listing> {
        let term = query.map(str::trim).filter(|text| !text.is_empty());
        let books = self.books(user).await?;
        let mut all: Vec<ContactSummary> = Vec::new();
        let mut is_truncated = false;
        for entry in books.iter().filter(|found| {
            found.role.sees_details() && book.is_none_or(|wanted| wanted == found.home_uri)
        }) {
            let rows = self
                .collections
                .search(
                    entry.collection.owner_id,
                    Kind::AddressBook,
                    &entry.collection.uri,
                    term,
                )
                .await?;
            is_truncated |=
                i64::try_from(rows.len()).unwrap_or(i64::MAX) >= crate::collections::MAX_QUERY_ROWS;
            for object in rows {
                if let Ok(node) = parse_card(&object.data) {
                    all.push(views::summary(&node, &entry.home_uri, &object.etag));
                }
            }
        }
        let mut counts: std::collections::BTreeMap<String, i64> = std::collections::BTreeMap::new();
        for summary in &all {
            for name in &summary.labels {
                *counts.entry(name.clone()).or_default() += 1;
            }
        }
        all.retain(|summary| {
            label.is_none_or(|wanted| {
                if wanted.eq_ignore_ascii_case(card::FAVORITES_LABEL) {
                    summary.is_favorite
                } else {
                    summary.labels.iter().any(|name| name == wanted)
                }
            })
        });
        all.sort_by_key(|summary| (summary.full_name.to_lowercase(), summary.id.clone()));
        let total = i64::try_from(all.len()).unwrap_or(i64::MAX);
        let contacts = all
            .into_iter()
            .skip(offset)
            .take(limit.clamp(1, MAX_PAGE))
            .collect();
        let labels = counts
            .into_iter()
            .map(|(name, count)| LabelCount { name, count })
            .collect();
        Ok(Listing {
            contacts,
            labels,
            total,
            is_truncated,
        })
    }

    pub(super) async fn commit(&self, actor: i64, target: &Target, ops: &[Op]) -> Result<Changed> {
        let batch = self
            .collections
            .apply(actor, target.owner, Kind::AddressBook, ops)
            .await?;
        changed(batch, target.owner_name.as_deref())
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

    pub async fn create(
        &self,
        user: i64,
        book: &str,
        fields: &ContactFields,
        photo: Option<&str>,
    ) -> Result<Changed> {
        let target = self.target(user, book).await?;
        target.require_write()?;
        check_fields(fields)?;
        let uid = random_token(32).to_lowercase();
        let mut node = write::new_card(&uid, fields, &stamp())?;
        if let Some(url) = photo {
            let patch = ContactPatch {
                photo: Some(Some(url.to_owned())),
                ..ContactPatch::default()
            };
            write::apply(&mut node, &patch, &stamp())?;
        }
        self.commit(
            user,
            &target,
            &[put_op(
                &target.uri,
                &format!("{uid}.vcf"),
                node.render(),
                Condition::MustNotExist,
            )],
        )
        .await
    }

    pub async fn update(
        &self,
        user: i64,
        book: &str,
        uid: &str,
        patch: &ContactPatch,
        expected_etag: &str,
    ) -> Result<Changed> {
        check_patch(patch)?;
        let target = self.target(user, book).await?;
        target.require_write()?;
        let (object, mut node) = self.load(target.owner, &target.uri, uid).await?;
        if object.etag != expected_etag {
            return Err(Error::Changed);
        }
        write::apply(&mut node, patch, &stamp())?;
        self.commit(
            user,
            &target,
            &[put_op(
                &target.uri,
                &object.uri,
                node.render(),
                Condition::EtagIs(object.etag),
            )],
        )
        .await
    }

    pub async fn delete(
        &self,
        user: i64,
        book: &str,
        uid: &str,
        expected_etag: Option<&str>,
    ) -> Result<Changed> {
        let target = self.target(user, book).await?;
        target.require_write()?;
        let (object, _) = self.load(target.owner, &target.uri, uid).await?;
        if expected_etag.is_some_and(|etag| etag != object.etag) {
            return Err(Error::Changed);
        }
        self.commit(
            user,
            &target,
            &[remove_op(&target.uri, &object.uri, &object.etag)],
        )
        .await
    }

    pub async fn relabel(
        &self,
        user: i64,
        book: &str,
        uids: &[String],
        add: &[String],
        remove: &[String],
    ) -> Result<Changed> {
        if uids.is_empty() || uids.len() > 500 {
            return Err(Error::invalid("uids", "choose 1 to 500 contacts"));
        }
        let target = self.target(user, book).await?;
        target.require_write()?;
        let mut ops = Vec::new();
        for uid in uids {
            let (object, mut node) = self.load(target.owner, &target.uri, uid).await?;
            let mut labels = card::labels(&node);
            labels.retain(|name| !remove.contains(name));
            let fresh: Vec<String> = add
                .iter()
                .filter(|name| !labels.contains(name))
                .cloned()
                .collect();
            labels.extend(fresh);
            let patch = ContactPatch {
                labels: Some(labels),
                ..ContactPatch::default()
            };
            check_patch(&patch)?;
            write::apply(&mut node, &patch, &stamp())?;
            ops.push(put_op(
                &target.uri,
                &object.uri,
                node.render(),
                Condition::EtagIs(object.etag),
            ));
        }
        self.commit(user, &target, &ops).await
    }
}
