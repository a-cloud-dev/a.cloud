use acloud_core::files::Entry;
use axum::http::StatusCode;
use axum::response::Response;

use crate::error::DavError;
use crate::files_row::{FileRow, NO_DEAD};
use crate::get::serve;
use crate::headers::plain;
use crate::path::{Area, parse_destination};
use crate::propfind::{Depth, Plan};
use crate::props::Known;
use crate::render::Ctx;
use crate::resolve::entry_path;
use crate::rows::{Kind, TrashRow, VirtualRow};
use crate::state::Call;

const TRASH: &str = "trash";
const RESTORE: &str = "restore";

pub(crate) fn item_name(entry: &Entry) -> String {
    format!(
        "{}.d{}",
        entry.node.name,
        entry.node.trashed_at.unwrap_or(0)
    )
}

async fn find_item(call: &Call, name: &str) -> Result<Entry, DavError> {
    let items = call.cloud().files.trashed(call.user_id()).await?;
    items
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
        let children = call
            .cloud()
            .files
            .children(call.user_id(), current.node.id)
            .await?;
        current = children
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

async fn location_of(call: &Call, plan: &Plan, entry: &Entry) -> Result<Option<String>, DavError> {
    if !plan.wants(Known::TrashLocation) {
        return Ok(None);
    }
    Ok(Some(entry_path(call, entry).await?.join("/")))
}

async fn push_entries(
    call: &Call,
    plan: &Plan,
    multistatus: &mut crate::render::Multistatus<'_>,
    entries: &[Entry],
    prefix: &str,
    is_top: bool,
) -> Result<(), DavError> {
    for entry in entries {
        let location = location_of(call, plan, entry).await?;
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
    Ok(multistatus.finish())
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
            Ok(multistatus.finish())
        }
        [only] if only == TRASH => {
            let own = call.route.href();
            let items = if depth == Depth::One {
                call.cloud().files.trashed(call.user_id()).await?
            } else {
                Vec::new()
            };
            let mut multistatus = plan.multistatus(ctx, items.len() + 1);
            multistatus.push(&collection(&own, TRASH));
            push_entries(call, plan, &mut multistatus, &items, &own, true).await?;
            Ok(multistatus.finish())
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
        call.cloud()
            .files
            .children(call.user_id(), entry.node.id)
            .await?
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
    let location = location_of(call, plan, &entry).await?;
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
    Ok(multistatus.finish())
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
    call.cloud()
        .files
        .restore(call.user_id(), entry.node.id)
        .await?;
    Ok(plain(StatusCode::CREATED))
}

pub(crate) async fn delete(call: Call) -> Result<Response, DavError> {
    match call.route.segments.as_slice() {
        [only] if only == TRASH => {
            call.cloud().files.empty_trash(call.user_id()).await?;
            Ok(plain(StatusCode::NO_CONTENT))
        }
        [first, name] if first == TRASH => {
            let entry = find_item(&call, name).await?;
            call.cloud()
                .files
                .purge(call.user_id(), entry.node.id)
                .await?;
            Ok(plain(StatusCode::NO_CONTENT))
        }
        _ => Err(DavError::forbidden(
            "Not allowed to delete this from the trash bin",
        )),
    }
}
