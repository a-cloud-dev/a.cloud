use acloud_core::collections::{Collection, ShareEntry, SharedWith};
use axum::response::Response;

use super::principal_href;
use super::resolved::resolve;
use super::rows::{CollectionRow, ObjectRow, Shared};
use crate::error::DavError;
use crate::propfind::{Depth, Plan};
use crate::props::Known;
use crate::render::{Ctx, Multistatus};
use crate::rows::{Kind, VirtualRow};
use crate::state::Call;

const COLLECTION_DEFAULTS: [Known; 11] = [
    Known::ResourceType,
    Known::DisplayName,
    Known::GetCtag,
    Known::SyncToken,
    Known::SupportedReportSet,
    Known::CurrentUserPrivilegeSet,
    Known::Owner,
    Known::ETag,
    Known::ContentLength,
    Known::ContentType,
    Known::LastModified,
];

pub(crate) fn defaults() -> Vec<crate::props::Prop> {
    COLLECTION_DEFAULTS
        .iter()
        .copied()
        .map(crate::props::Prop::Known)
        .collect()
}

pub(crate) async fn run(call: &Call, depth: Depth, plan: &Plan) -> Result<Response, DavError> {
    let instance = call.dav.instance().await?;
    let ctx = Ctx::new(instance, None);
    match call.route.segments.as_slice() {
        [] => home(call, depth, plan, ctx).await,
        [uri] => collection(call, depth, plan, ctx, uri).await,
        [uri, object] => single(call, plan, ctx, uri, object).await,
        _ => Err(DavError::not_found()),
    }
}

async fn invited(call: &Call, plan: &Plan, uri: &str) -> Vec<ShareEntry> {
    if !plan.wants(Known::Invite) {
        return Vec::new();
    }
    call.cloud()
        .collections
        .shares_of(call.user_id(), uri)
        .await
        .unwrap_or_default()
}

async fn home(call: &Call, depth: Depth, plan: &Plan, ctx: Ctx<'_>) -> Result<Response, DavError> {
    let own = call.route.href();
    let principal = principal_href(&call.user.username);
    let (collections, shared): (Vec<Collection>, Vec<SharedWith>) = if depth == Depth::One {
        let list = call.cloud().collections.list(call.user_id()).await?;
        let shared = call.cloud().collections.shared_with(call.user_id()).await?;
        (list, shared)
    } else {
        call.cloud().collections.list(call.user_id()).await?;
        (Vec::new(), Vec::new())
    };
    let mut multistatus = plan.multistatus(ctx, collections.len() + shared.len() + 1);
    multistatus.push(&VirtualRow {
        href: &own,
        name: &call.user.username,
        kind: Kind::Collection,
        principal_href: &principal,
    });
    for found in &collections {
        let people = invited(call, plan, &found.uri).await;
        multistatus.push(&CollectionRow {
            collection: found,
            base: &call.route.base,
            principal_href: &principal,
            shared: None,
            invited: &people,
        });
    }
    push_shared(&mut multistatus, call, &principal, &shared);
    Ok(multistatus.finish())
}

fn push_shared(
    multistatus: &mut Multistatus<'_>,
    call: &Call,
    principal: &str,
    shared: &[SharedWith],
) {
    let owners: Vec<String> = shared
        .iter()
        .map(|entry| principal_href(&entry.owner_username))
        .collect();
    let infos: Vec<Shared<'_>> = shared
        .iter()
        .zip(&owners)
        .map(|(entry, owner)| Shared {
            home: &entry.home_uri,
            role: entry.role,
            owner_principal: owner,
            owner_display: &entry.owner_display_name,
        })
        .collect();
    for (entry, info) in shared.iter().zip(&infos) {
        multistatus.push(&CollectionRow {
            collection: &entry.collection,
            base: &call.route.base,
            principal_href: principal,
            shared: Some(info),
            invited: &[],
        });
    }
}

async fn collection(
    call: &Call,
    depth: Depth,
    plan: &Plan,
    ctx: Ctx<'_>,
    uri: &str,
) -> Result<Response, DavError> {
    let access = resolve(call, uri).await?;
    let found = call
        .cloud()
        .collections
        .find(access.owner, &access.uri)
        .await?;
    let heads = if depth == Depth::One {
        call.cloud()
            .collections
            .heads(access.owner, &access.uri)
            .await?
    } else {
        Vec::new()
    };
    let principal = principal_href(&call.user.username);
    let people = if access.is_shared() {
        Vec::new()
    } else {
        invited(call, plan, uri).await
    };
    let owner = access.owner_name.as_deref().map(principal_href);
    let owner_display = match &access.owner_name {
        Some(name) => call
            .cloud()
            .collections
            .user_by_name(name)
            .await?
            .map(|user| user.display_name)
            .unwrap_or_default(),
        None => String::new(),
    };
    let info = owner.as_deref().map(|owner| Shared {
        home: uri,
        role: access.role,
        owner_principal: owner,
        owner_display: &owner_display,
    });
    let mut multistatus = plan.multistatus(ctx, heads.len() + 1);
    multistatus.push(&CollectionRow {
        collection: &found,
        base: &call.route.base,
        principal_href: &principal,
        shared: info.as_ref(),
        invited: &people,
    });
    let prefix = super::collection_href(call, uri);
    for head in &heads {
        multistatus.push(&ObjectRow::from_head(head, &prefix));
    }
    Ok(multistatus.finish())
}

async fn single(
    call: &Call,
    plan: &Plan,
    ctx: Ctx<'_>,
    uri: &str,
    object: &str,
) -> Result<Response, DavError> {
    let access = resolve(call, uri).await?;
    let found = call
        .cloud()
        .collections
        .object(access.owner, &access.uri, object)
        .await?;
    let prefix = super::collection_href(call, uri);
    let mut multistatus = plan.multistatus(ctx, 1);
    multistatus.push(&ObjectRow::from_object(&found, &prefix));
    Ok(multistatus.finish())
}
