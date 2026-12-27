use acloud_api::{LiveJoinAnswer, LiveOpsAnswer, LiveOutcome};
use acloud_core::capabilities::RoomRights;
use acloud_platform::{Appended, LiveFeeds, Membership, Room};
use acloud_runtime::{Caller, Identity};
use axum::Extension;
use axum::http::HeaderMap;
use laravel::prelude::*;

use crate::http::handlers::admin_component_views::runtime_failure;
use crate::http::handlers::plugin_api::{caller, refuse_other_sites};
use crate::http::middleware::zone::ResolvedZone;
use crate::http::{Failure, Result};
use crate::services::component_runtime::ComponentRuntime;
use crate::support::Account;

#[laravel::input]
#[validate(authenticated)]
pub struct Join {
    #[validate(required)]
    stream: String,
    #[validate(required)]
    digest: String,
    after: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Ops {
    #[validate(required)]
    member: String,
    after: i64,
    #[validate(required)]
    batch: String,
    ops: Vec<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Presence {
    #[validate(required)]
    member: String,
    state: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Signal {
    #[validate(required)]
    member: String,
    #[validate(required)]
    data: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Snapshot {
    #[validate(required)]
    member: String,
    version: i64,
    data: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Leave {
    #[validate(required)]
    member: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Needs {
    Read,
    Write,
}

struct Place {
    caller: Caller,
    person: i64,
    room: Room,
}

struct Allowed {
    digest: String,
    membership: Membership,
}

fn place(account: &Account, zone: &ResolvedZone, path: (String, String, String)) -> Place {
    let caller = caller(account, zone);
    let (plugin, kind, id) = path;
    let room = Room {
        tenant: caller.tenant.as_str().to_owned(),
        plugin,
        kind,
        id,
    };
    Place {
        person: account.user.id,
        caller,
        room,
    }
}

fn status(code: u16) -> Failure {
    Failure::from(laravel::abort(code))
}

impl Place {
    async fn access(
        &self,
        runtime: &ComponentRuntime,
        needs: Needs,
    ) -> Result<(String, RoomRights)> {
        if !matches!(self.caller.identity, Identity::User(_)) {
            return Err(status(403));
        }
        let flight = runtime.flight().await.map_err(runtime_failure)?;
        let (digest, rights) = flight
            .room_access(
                &self.room.plugin,
                &self.caller,
                (&self.room.kind, &self.room.id),
            )
            .await
            .map_err(runtime_failure)?;
        let is_allowed = match needs {
            Needs::Read => rights.read,
            Needs::Write => rights.write,
        };
        if is_allowed {
            Ok((digest, rights))
        } else {
            Err(status(403))
        }
    }

    async fn member(
        &self,
        (live, runtime): (&LiveFeeds, &ComponentRuntime),
        member: &str,
        needs: Needs,
    ) -> Result<Allowed> {
        let (digest, _) = self.access(runtime, needs).await?;
        self.allowed(digest, live.rooms.member(member).await?)
    }

    async fn writer(
        &self,
        (live, runtime): (&LiveFeeds, &ComponentRuntime),
        member: &str,
    ) -> Result<Allowed> {
        let (digest, _) = self.access(runtime, Needs::Write).await?;
        self.allowed(digest, live.rooms.writer(member).await?)
    }

    fn allowed(&self, digest: String, found: Option<Membership>) -> Result<Allowed> {
        let membership = found
            .filter(|held| held.person == self.person && held.room == self.room)
            .ok_or_else(|| status(410))?;
        Ok(Allowed { digest, membership })
    }

    async fn require_one_version(&self, live: &LiveFeeds, allowed: &Allowed) -> Result<()> {
        if allowed.membership.digest == allowed.digest {
            return Ok(());
        }
        let roster = live.rooms.roster(&self.room).await?;
        if roster.iter().any(|member| member.digest == allowed.digest) {
            return Err(status(410));
        }
        Ok(())
    }
}

pub(crate) async fn join(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(path): Params<(String, String, String)>,
    headers: HeaderMap,
    live: Inject<LiveFeeds>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<Join>,
) -> Result<Json<LiveJoinAnswer>> {
    refuse_other_sites(&headers)?;
    let place = place(&account, &zone, path);
    let (digest, _) = place.access(&runtime, Needs::Read).await?;
    if digest != input.digest {
        return Err(status(409));
    }
    let member = live
        .rooms
        .join(&place.room, &input.stream, place.person, &digest)
        .await?;
    live.rooms
        .welcome(&place.room, &member, &input.stream, input.after)
        .await?;
    Ok(Json(LiveJoinAnswer { member }))
}

pub(crate) async fn ops(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(path): Params<(String, String, String)>,
    headers: HeaderMap,
    live: Inject<LiveFeeds>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<Ops>,
) -> Result<Json<LiveOpsAnswer>> {
    refuse_other_sites(&headers)?;
    let place = place(&account, &zone, path);
    let allowed = place.writer((&live, &runtime), &input.member).await?;
    place.require_one_version(&live, &allowed).await?;
    let appended = live
        .rooms
        .append(
            &place.room,
            place.person,
            &input.batch,
            input.after,
            &input.ops,
        )
        .await?;
    let (outcome, version) = match appended {
        Appended::Stored { version } => (LiveOutcome::Stored, version),
        Appended::Behind { version } => (LiveOutcome::Behind, version),
        Appended::SnapshotNeeded => (LiveOutcome::Full, input.after),
    };
    Ok(Json(LiveOpsAnswer { outcome, version }))
}

pub(crate) async fn presence(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(path): Params<(String, String, String)>,
    headers: HeaderMap,
    live: Inject<LiveFeeds>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<Presence>,
) -> Result<StatusCode> {
    refuse_other_sites(&headers)?;
    let place = place(&account, &zone, path);
    place
        .member((&live, &runtime), &input.member, Needs::Read)
        .await?;
    let rooms = &live.rooms;
    let is_seated = match &input.state {
        Some(state) => rooms.presence(&place.room, &input.member, state).await?,
        None => rooms.seen(&input.member).await?,
    };
    if is_seated {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(status(410))
    }
}

pub(crate) async fn signal(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(path): Params<(String, String, String)>,
    headers: HeaderMap,
    live: Inject<LiveFeeds>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<Signal>,
) -> Result<StatusCode> {
    refuse_other_sites(&headers)?;
    let place = place(&account, &zone, path);
    place
        .member((&live, &runtime), &input.member, Needs::Read)
        .await?;
    live.rooms
        .signal(&place.room, &input.member, &input.data)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn snapshot(
    Authenticated(account): Authenticated<Account>,
    Extension(zone): Extension<ResolvedZone>,
    Params(path): Params<(String, String, String)>,
    headers: HeaderMap,
    live: Inject<LiveFeeds>,
    runtime: Inject<ComponentRuntime>,
    Valid(input): Valid<Snapshot>,
) -> Result<StatusCode> {
    refuse_other_sites(&headers)?;
    let place = place(&account, &zone, path);
    let allowed = place
        .member((&live, &runtime), &input.member, Needs::Write)
        .await?;
    place.require_one_version(&live, &allowed).await?;
    let taken = live
        .rooms
        .snapshot(
            &place.room,
            place.person,
            input.version,
            input.data.as_deref().unwrap_or_default(),
        )
        .await?;
    Ok(if taken {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::CONFLICT
    })
}

pub(crate) async fn leave(
    Authenticated(account): Authenticated<Account>,
    headers: HeaderMap,
    live: Inject<LiveFeeds>,
    Valid(input): Valid<Leave>,
) -> Result<StatusCode> {
    refuse_other_sites(&headers)?;
    live.rooms.leave(&input.member, account.user.id).await?;
    Ok(StatusCode::NO_CONTENT)
}
