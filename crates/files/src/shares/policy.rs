use std::collections::HashMap;

use acloud_base::secret::unix_now;
use acloud_base::{Ctx, Error, Result, settings};
use sqlx::PgConnection;

use super::SHARE_LINK;

const MAX_DAYS: i64 = 3650;
const SECONDS_PER_DAY: i64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkPolicy {
    pub is_on: bool,
    pub days: Option<i64>,
    pub needs_password: bool,
}

impl LinkPolicy {
    pub const ON: &str = "links.enabled";
    pub const DAYS: &str = "links.expiry_days";
    pub const PASSWORD: &str = "links.password_required";

    pub fn of(settings: &HashMap<String, String>) -> Self {
        let stored = |key: &str| settings.get(key).map(String::as_str);
        Self {
            is_on: stored(Self::ON).is_none_or(|text| text == "true"),
            days: stored(Self::DAYS)
                .map(|text| {
                    let days = text.parse().ok();
                    days.filter(|days| (0..=MAX_DAYS).contains(days))
                        .unwrap_or(1)
                })
                .filter(|days| *days > 0),
            needs_password: stored(Self::PASSWORD).is_some_and(|text| text != "false"),
        }
    }
}

pub(super) async fn require_link(
    c: &mut PgConnection,
    ctx: &Ctx<'_>,
    has_password: bool,
) -> Result<Option<i64>> {
    let keys = [LinkPolicy::ON, LinkPolicy::DAYS, LinkPolicy::PASSWORD];
    let policy = LinkPolicy::of(&settings(c, &keys).await?);
    if !policy.is_on {
        return Err(Error::Forbidden);
    }
    if policy.needs_password && !has_password {
        return Err(Error::invalid(
            "password",
            "links need a password on this server",
        ));
    }
    ctx.require(c, SHARE_LINK).await?;
    Ok(policy.days.map(|days| unix_now() + days * SECONDS_PER_DAY))
}
