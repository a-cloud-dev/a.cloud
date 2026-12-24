use acloud_core::collections::{Role, split_home_uri};

use crate::error::DavError;
use crate::state::Call;

#[derive(Clone, Debug)]
pub(crate) struct Resolved {
    pub owner: i64,
    pub uri: String,
    pub role: Role,
    pub owner_name: Option<String>,
}

pub(crate) async fn resolve(call: &Call, home: &str) -> Result<Resolved, DavError> {
    let access = call
        .cloud()
        .collections
        .access(call.user_id(), home)
        .await?;
    Ok(Resolved {
        owner: access.owner_id,
        uri: access.collection.uri,
        role: access.role,
        owner_name: split_home_uri(home).map(|(_, name)| name.to_owned()),
    })
}

impl Resolved {
    pub(crate) fn require_write(&self) -> Result<(), DavError> {
        if self.role.can_write() {
            Ok(())
        } else {
            Err(DavError::forbidden("This address book is shared read-only"))
        }
    }

    pub(crate) fn is_shared(&self) -> bool {
        self.owner_name.is_some()
    }
}
