use std::collections::BTreeSet;

use super::write::{Operation, Writing, Written, uid_of, uri_for};
use super::{Capabilities, CapabilityError, CapabilityResult, holder, number};
use crate::collections::{Addition, add_in, are_new};

fn additions(operations: &[Operation]) -> Option<(&str, Vec<(&str, &str)>)> {
    let collection = operations.first()?.key().collection.as_str();
    let mut seen = BTreeSet::new();
    let found = operations
        .iter()
        .map(|operation| match operation {
            Operation::Put {
                key,
                data,
                etag: None,
            } if key.collection == collection && seen.insert(key.uid.as_str()) => {
                Some((key.uid.as_str(), data.as_str()))
            }
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some((collection, found))
}

impl Capabilities {
    pub(super) async fn add_together(
        &self,
        writing: &mut Writing<'_>,
        operations: &[Operation],
    ) -> CapabilityResult<bool> {
        let Some((collection, wanted)) = additions(operations) else {
            return Ok(false);
        };
        let id = number(collection)?;
        let kind = holder(&writing.all, id)?.kind();
        let mut new = Vec::with_capacity(wanted.len());
        for (uid, data) in wanted {
            if uid_of(data, kind)? != uid {
                return Err(CapabilityError::Invalid(
                    "the UID differs from the key".into(),
                ));
            }
            new.push(Addition {
                uid: uid.to_owned(),
                uri: uri_for(uid, kind),
                data: data.to_owned(),
            });
        }
        let target = &holder(&writing.all, id)?.collection;
        if !are_new(&mut writing.tx, target, &new).await? {
            return Ok(false);
        }
        for one in &mut new {
            if let Some(text) = self.schedule(writing, id, None, Some(&one.data)).await? {
                one.data = text;
            }
        }
        let held = holder(&writing.all, id)?;
        let etags = add_in(&mut writing.tx, &held.collection, kind, &new).await?;
        let items = new.into_iter().zip(etags).map(|(one, etag)| Written {
            key: held.key(one.uid),
            etag: Some(etag),
        });
        writing.applied.items.extend(items);
        Ok(true)
    }
}
