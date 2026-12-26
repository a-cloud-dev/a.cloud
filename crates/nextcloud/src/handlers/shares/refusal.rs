use acloud_base::{Ctx, Result, Verdict, settings};
use acloud_core::Cloud;
use acloud_files::shares::{LinkPolicy, SHARE_LINK};
use acloud_files::{Permissions, Which, find};

const LINKS_ARE_OFF: &str = "Links are turned off on this server";
const NO_LINKS: &str = "You are not allowed to share with a link";
const NO_SHARING: &str = "You are not allowed to share this item";
const TOO_MUCH: &str = "You cannot give more than you have";

pub(super) async fn reason(
    cloud: &Cloud,
    person: i64,
    node: i64,
    is_link: bool,
) -> Result<&'static str> {
    let mut c = cloud.base.connection().await?;
    let ctx = Ctx::person(person, &cloud.iam);
    if is_link {
        let policy = LinkPolicy::of(&settings(&mut c, &[LinkPolicy::ON]).await?);
        if !policy.is_on {
            return Ok(LINKS_ARE_OFF);
        }
        let verdict = ctx.gate.allows(&mut c, ctx.actor, SHARE_LINK).await?;
        if verdict != Verdict::Allowed {
            return Ok(NO_LINKS);
        }
    }
    let found = find(&mut c, &ctx, Which::Ids(&[node])).await?;
    let may_share = |entry: &acloud_files::Entry| entry.permissions.allows(Permissions::SHARE);
    Ok(if found.first().is_some_and(may_share) {
        TOO_MUCH
    } else {
        NO_SHARING
    })
}
