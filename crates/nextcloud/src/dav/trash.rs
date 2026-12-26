use std::collections::HashMap;

use acloud_files::{Crumb, Entry, Of, empty_my_trash, purge, restore as restore_all, whole};
use axum::http::StatusCode;
use axum::response::Response;

use crate::dav::error::DavError;
use crate::dav::files_row::{FileRow, NO_DEAD};
use crate::dav::get::serve;
use crate::dav::headers::plain;
use crate::dav::path::{Area, parse_destination};
use crate::dav::propfind::{Depth, Plan};
use crate::dav::props::Known;
use crate::dav::render::Ctx;
use crate::dav::resolve::{entry_path, trails};
use crate::dav::rows::{Kind, TrashRow, VirtualRow};
use crate::dav::state::Call;

const TRASH: &str = "trash";
const RESTORE: &str = "restore";

pub(crate) fn item_name(entry: &Entry) -> String {
    format!(
        "{}.d{}",
        entry.node.name,
        entry.node.trashed_at.unwrap_or(0)
    )
}

async fn listed(call: &Call, of: Of<'_>) -> Result<Vec<Entry>, DavError> {
    let mut c = call.cloud().base.connection().await?;
    Ok(whole(&mut c, &call.ctx(), of).await?)
}

async fn find_item(call: &Call, name: &str) -> Result<Entry, DavError> {
    listed(call, Of::Trashed)
        .await?
        .into_iter()
        .find(|entry| item_name(entry) == name)
        .ok_or_else(DavError::not_found)
}

async fn walk(call: &Call, below_trash: &[String]) -> Result<Entry, DavError> {
    let Some((item, rest)) = below_trash.split_first() else {
        return Err(DavError::not_found());
    };
    let mut current = find_item(call, item).await?;
    for name in rest {
        current = listed(call, Of::Folder(current.node.id))
            .await?
            .into_iter()
            .find(|child| &child.node.name == name)
            .ok_or_else(DavError::not_found)?;
    }
    Ok(current)
}

pub(crate) async fn get(call: Call, is_head: bool) -> Result<Response, DavError> {
    match call.route.segments.split_first() {
        Some((first, rest)) if first == TRASH && !rest.is_empty() => {
            let entry = walk(&call, rest).await?;
            serve(&call, entry, is_head).await
        }
        _ => Err(DavError::method_not_allowed(
            "Trash collections cannot be downloaded",
        )),
    }
}

fn collection<'a>(href: &'a str, name: &'a str) -> VirtualRow<'a> {
    VirtualRow {
        href,
        name,
        kind: Kind::Collection,
        principal_href: "",
    }
}

type Trails = HashMap<i64, Vec<Crumb>>;

async fn trails_of(
    call: &Call,
    plan: &Plan,
    entries: &[Entry],
) -> Result<Option<Trails>, DavError> {
    if !plan.wants(Known::TrashLocation) {
        return Ok(None);
    }
    let mut c = call.cloud().base.connection().await?;
    Ok(Some(trails(&mut c, &call.ctx(), entries).await?))
}

fn location_of(trails: Option<&Trails>, entry: &Entry) -> Option<String> {
    trails.map(|trails| entry_path(trails, entry).join("/"))
}

async fn push_entries(
    call: &Call,
    plan: &Plan,
    multistatus: &mut crate::dav::render::Multistatus<'_>,
    entries: &[Entry],
    prefix: &str,
    is_top: bool,
) -> Result<(), DavError> {
    let trails = trails_of(call, plan, entries).await?;
    for entry in entries {
        let location = location_of(trails.as_ref(), entry);
        let name = if is_top {
            item_name(entry)
        } else {
            entry.node.name.clone()
        };
        multistatus.push(&TrashRow {
            file: FileRow {
                dead: NO_DEAD,
                entry,
                prefix,
                name: &name,
                counts: None,
            },
            location: location.as_deref(),
        });
    }
    Ok(())
}

async fn home(call: &Call, depth: Depth, plan: &Plan, ctx: Ctx<'_>) -> Result<Response, DavError> {
    let own = call.route.href();
    let user = call.route.user.as_deref().unwrap_or_default();
    let mut multistatus = plan.multistatus(ctx, 3);
    multistatus.push(&collection(&own, user));
    if depth == Depth::One {
        let restore = format!("{own}{RESTORE}/");
        let trash = format!("{own}{TRASH}/");
        multistatus.push(&collection(&restore, RESTORE));
        multistatus.push(&collection(&trash, TRASH));
    }
    multistatus.finish()
}

pub(crate) async fn propfind(call: &Call, depth: Depth, plan: &Plan) -> Result<Response, DavError> {
    let instance = call.dav.instance().await?;
    let ctx = Ctx::new(instance, None);
    match call.route.segments.as_slice() {
        [] => home(call, depth, plan, ctx).await,
        [only] if only == RESTORE => {
            let own = call.route.href();
            let mut multistatus = plan.multistatus(ctx, 1);
            multistatus.push(&collection(&own, RESTORE));
            multistatus.finish()
        }
        [only] if only == TRASH => {
            let own = call.route.href();
            let items = if depth == Depth::One {
                listed(call, Of::Trashed).await?
            } else {
                Vec::new()
            };
            let mut multistatus = plan.multistatus(ctx, items.len() + 1);
            multistatus.push(&collection(&own, TRASH));
            push_entries(call, plan, &mut multistatus, &items, &own, true).await?;
            multistatus.finish()
        }
        [first, rest @ ..] if first == TRASH => item(call, depth, plan, ctx, rest).await,
        _ => Err(DavError::not_found()),
    }
}

async fn item(
    call: &Call,
    depth: Depth,
    plan: &Plan,
    ctx: Ctx<'_>,
    rest: &[String],
) -> Result<Response, DavError> {
    let entry = walk(call, rest).await?;
    let children = if depth == Depth::One && entry.node.is_dir {
        listed(call, Of::Folder(entry.node.id)).await?
    } else {
        Vec::new()
    };
    let mut multistatus = plan.multistatus(ctx, children.len() + 1);
    let prefix = call.route.parent_prefix();
    let is_top = rest.len() == 1;
    let own_name = if is_top {
        item_name(&entry)
    } else {
        entry.node.name.clone()
    };
    let trails = trails_of(call, plan, std::slice::from_ref(&entry)).await?;
    let location = location_of(trails.as_ref(), &entry);
    multistatus.push(&TrashRow {
        file: FileRow {
            dead: NO_DEAD,
            entry: &entry,
            prefix: &prefix,
            name: &own_name,
            counts: None,
        },
        location: location.as_deref(),
    });
    let own_href = call.route.href();
    push_entries(call, plan, &mut multistatus, &children, &own_href, false).await?;
    multistatus.finish()
}

pub(crate) async fn restore(call: Call) -> Result<Response, DavError> {
    let [first, name] = call.route.segments.as_slice() else {
        return Err(DavError::forbidden(
            "Only top level trash items can be restored",
        ));
    };
    if first != TRASH {
        return Err(DavError::forbidden("Only trash items can be restored"));
    }
    let raw = call
        .header("destination")
        .ok_or_else(|| DavError::bad_request("The Destination header is required"))?;
    let destination = parse_destination(raw, call.header("host"))?;
    let restores = destination.area == Area::Trash
        && destination.is_owned_by(&call.user)
        && destination.segments.first().map(String::as_str) == Some(RESTORE);
    if !restores {
        return Err(DavError::forbidden(
            "Trash items can only be moved to the restore folder",
        ));
    }
    let entry = find_item(&call, name).await?;
    let mut tx = call.cloud().base.begin();
    restore_all(&mut tx, &call.ctx(), &[entry.node.id]).await?;
    tx.commit().await?;
    Ok(plain(StatusCode::CREATED))
}

pub(crate) async fn delete(call: Call) -> Result<Response, DavError> {
    match call.route.segments.as_slice() {
        [only] if only == TRASH => {
            let mut tx = call.cloud().base.begin();
            empty_my_trash(&mut tx, &call.ctx()).await?;
            tx.commit().await?;
            Ok(plain(StatusCode::NO_CONTENT))
        }
        [first, name] if first == TRASH => {
            let entry = find_item(&call, name).await?;
            let mut tx = call.cloud().base.begin();
            purge(&mut tx, &call.ctx(), &[entry.node.id]).await?;
            tx.commit().await?;
            Ok(plain(StatusCode::NO_CONTENT))
        }
        _ => Err(DavError::forbidden(
            "Not allowed to delete this from the trash bin",
        )),
    }
}
