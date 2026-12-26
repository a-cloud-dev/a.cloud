use std::collections::HashMap;

use acloud_base::{Ctx, Error};
use acloud_core::Cloud;
use acloud_files::shares::{Share, SharedWith};
use acloud_files::{Crumb, Entry, Which, find, paths};
use serde_json::{Value, json};

use super::{GROUP_SHARE, HIDDEN_PASSWORD, LINK_SHARE, USER_SHARE, dates};
use crate::previews::Previews;

pub(super) struct Teller<'a> {
    cloud: &'a Cloud,
    previews: &'a dyn Previews,
    person: i64,
}

impl<'a> Teller<'a> {
    pub(super) fn new(cloud: &'a Cloud, previews: &'a dyn Previews, person: i64) -> Self {
        Self {
            cloud,
            previews,
            person,
        }
    }

    pub(super) async fn one(&self, share: &Share) -> laravel::Result<Value> {
        let mut told = self.all(std::slice::from_ref(share)).await?;
        Ok(told.remove(0))
    }

    pub(super) async fn all(&self, shares: &[Share]) -> laravel::Result<Vec<Value>> {
        let mut nodes: Vec<i64> = shares.iter().map(|share| share.node_id).collect();
        nodes.sort_unstable();
        nodes.dedup();
        let mut c = self.cloud.base.connection().await?;
        let ctx = Ctx::person(self.person, &self.cloud.iam);
        let entries = find(&mut c, &ctx, Which::Ids(&nodes)).await?;
        let trails = paths(&mut c, &ctx, &nodes).await?;
        let known: HashMap<i64, Entry> = entries
            .into_iter()
            .map(|entry| (entry.node.id, entry))
            .collect();

        shares
            .iter()
            .map(|share| {
                let entry = known.get(&share.node_id).ok_or(Error::NotFound)?;
                let trail = trails.get(&share.node_id).map_or(&[][..], Vec::as_slice);
                let has_preview = self.previews.can_paint(&entry.node);
                Ok(described(share, entry, trail, has_preview))
            })
            .collect()
    }
}

fn described(share: &Share, entry: &Entry, trail: &[Crumb], has_preview: bool) -> Value {
    let names: Vec<&str> = trail.iter().skip(1).map(|crumb| &*crumb.name).collect();
    let path = format!("/{}", names.join("/"));
    let owner = &share.sharer;
    let node = &entry.node;
    let mut data = json!({
        "id": share.id.to_string(),
        "uid_owner": owner.username,
        "displayname_owner": owner.name,
        "permissions": share.permissions.bits(),
        "can_edit": true,
        "can_delete": true,
        "stime": share.created_at,
        "parent": null,
        "expiration": share.expires_at.and_then(dates::format),
        "token": null,
        "uid_file_owner": entry.owner.username,
        "note": "",
        "label": "",
        "displayname_file_owner": entry.owner.name,
        "path": path,
        "item_type": if node.is_dir { "folder" } else { "file" },
        "item_permissions": entry.permissions.bits(),
        "mimetype": node.mime,
        "has_preview": has_preview,
        "storage_id": format!("home::{}", entry.owner.username),
        "storage": 1,
        "item_source": node.id,
        "file_source": node.id,
        "file_parent": node.parent_id,
        "file_target": format!("/{}", entry.name),
        "item_size": node.size,
        "item_mtime": node.mtime,
        "hide_download": 0,
        "mail_send": 0,
    });
    let extra = grantee_fields(&share.with);
    if let (Value::Object(base), Value::Object(more)) = (&mut data, extra) {
        base.extend(more);
    }
    data
}

fn grantee_fields(with: &SharedWith) -> Value {
    match with {
        SharedWith::Person { person, email } => json!({
            "share_type": USER_SHARE,
            "share_with": person.username,
            "share_with_displayname": person.name,
            "share_with_displayname_unique": email.as_ref().unwrap_or(&person.username),
        }),
        SharedWith::Group { name, .. } => json!({
            "share_type": GROUP_SHARE,
            "share_with": name,
            "share_with_displayname": name,
        }),
        SharedWith::Link {
            token,
            has_password,
        } => json!({
            "share_type": LINK_SHARE,
            "token": token,
            "url": format!("{}/s/{token}", laravel::config().app.url),
            "share_with": if *has_password { Value::String(HIDDEN_PASSWORD.to_owned()) } else { Value::Null },
            "password": if *has_password { Value::String(HIDDEN_PASSWORD.to_owned()) } else { Value::Null },
            "share_with_displayname": "(Shared link)",
            "send_password_by_talk": false,
        }),
    }
}
