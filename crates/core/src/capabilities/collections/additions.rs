use std::collections::BTreeSet;

use super::write::{Operation, Writing, Written, require_uid, uri_for};
use super::{CapabilityResult, holder, number};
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

impl Writing {
    pub(super) async fn add_together(
        &mut self,
        operations: &[Operation],
    ) -> CapabilityResult<bool> {
        let Some((collection, wanted)) = additions(operations) else {
            return Ok(false);
        };
        let held = holder(&self.all, number(collection)?)?;
        let mut new = Vec::with_capacity(wanted.len());
        for (uid, data) in wanted {
            require_uid(data, uid)?;
            new.push(Addition {
                uid: uid.to_owned(),
                uri: uri_for(uid),
                data: data.to_owned(),
            });
        }
        if !are_new(&mut self.tx, &held.collection, &new).await? {
            return Ok(false);
        }
        let etags = add_in(&mut self.tx, &held.collection, &new).await?;
        let written = new.into_iter().zip(etags).map(|(one, etag)| Written {
            key: held.key(one.uid),
            etag: Some(etag),
        });
        self.written.extend(written);
        Ok(true)
    }
}
