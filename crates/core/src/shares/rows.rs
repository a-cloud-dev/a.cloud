use super::{Grantee, Share};
use crate::files::Permissions;
use crate::users::User;
use crate::{Error, Result};
use acloud_people::groups::Group;

use std::sync::LazyLock;

use crate::files::sql::assemble;

macro_rules! share_query {
    ($name:ident, $file:literal) => {
        pub(crate) static $name: LazyLock<String> =
            LazyLock::new(|| assemble(include_str!(concat!("../../sql/shares/", $file))));
    };
}

share_query!(OF_NODE, "of_node.sql");
share_query!(GIVEN_BY, "given_by.sql");
share_query!(FIND, "find.sql");
share_query!(BY_ID, "by_id.sql");
share_query!(OPEN_LINK, "open_link.sql");

#[derive(sqlx::FromRow)]
pub(crate) struct ShareRow {
    id: i64,
    node_id: i64,
    sharer_id: i64,
    permissions: i32,
    expires_at: Option<i64>,
    created_at: i64,
    token: Option<String>,
    has_password: bool,
    u_id: Option<i64>,
    u_username: Option<String>,
    u_display_name: Option<String>,
    u_email: Option<String>,
    u_is_admin: Option<bool>,
    u_is_disabled: Option<bool>,
    u_quota_bytes: Option<i64>,
    u_created_at: Option<i64>,
    g_id: Option<i64>,
    g_name: Option<String>,
    g_member_count: Option<i64>,
}

impl ShareRow {
    fn grantee(&self) -> Option<Grantee> {
        if let (Some(id), Some(username), Some(display_name)) =
            (self.u_id, &self.u_username, &self.u_display_name)
        {
            return Some(Grantee::User(User {
                id,
                username: username.clone(),
                display_name: display_name.clone(),
                email: self.u_email.clone(),
                email_confirmed: self.u_email.is_some(),
                is_admin: self.u_is_admin.unwrap_or(false),
                is_disabled: self.u_is_disabled.unwrap_or(false),
                quota_bytes: self.u_quota_bytes,
                created_at: self.u_created_at.unwrap_or(0),
                start_page: "home".to_owned(),
            }));
        }
        if let (Some(id), Some(name)) = (self.g_id, &self.g_name) {
            return Some(Grantee::Group(Group {
                id,
                name: name.clone(),
                member_count: self.g_member_count.unwrap_or(0),
            }));
        }
        self.token.clone().map(|token| Grantee::Link {
            token,
            has_password: self.has_password,
        })
    }

    pub(crate) fn into_share(self) -> Result<Share> {
        let grantee = self.grantee().ok_or(Error::NotFound)?;
        Ok(Share {
            id: self.id,
            node_id: self.node_id,
            sharer_id: self.sharer_id,
            grantee,
            permissions: Permissions::from_bits(self.permissions),
            expires_at: self.expires_at,
            created_at: self.created_at,
        })
    }
}
