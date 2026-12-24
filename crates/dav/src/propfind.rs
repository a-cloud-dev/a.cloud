use std::collections::HashMap;

use acloud_core::files::{Crumb, Entry};
use acloud_core::properties::DeadProperty;
use axum::body::Body;
use axum::http::header::HeaderName;
use axum::response::Response;

use crate::chunking;
use crate::error::DavError;
use crate::files_row::{FileRow, NO_DEAD};
use crate::locks::{LockView, root_href, view};
use crate::path::Area;
use crate::props::{Column, Known, Prop, all_known, columns, file_defaults, virtual_defaults};
use crate::render::{Ctx, Multistatus, wants_minimal};
use crate::resolve::entry_at;
use crate::rows::{Kind, VirtualRow};
use crate::state::Call;
use crate::trash;
use crate::xml::request::{PropfindKind, propfind, read_xml};

const DEPTH: HeaderName = HeaderName::from_static("depth");

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Depth {
    Zero,
    One,
}

pub(crate) struct Plan {
    pub columns: Vec<Column>,
    pub names_only: bool,
    pub minimal: bool,
    pub is_all: bool,
}

impl Plan {
    pub(crate) fn new(kind: PropfindKind, defaults: Vec<Prop>, minimal: bool) -> Self {
        let is_all = matches!(kind, PropfindKind::All);
        let (props, names_only) = match kind {
            PropfindKind::All => (defaults, false),
            PropfindKind::Names => (all_known(), true),
            PropfindKind::Props(props) => (props, false),
        };
        Self {
            columns: columns(&props),
            names_only,
            minimal,
            is_all,
        }
    }

    pub(crate) fn wants(&self, known: Known) -> bool {
        self.columns
            .iter()
            .any(|column| column.known == Some(known))
    }

    pub(crate) fn needs_dead(&self) -> bool {
        self.is_all || self.names_only || self.columns.iter().any(|column| column.unknown.is_some())
    }

    pub(crate) fn wants_counts(&self) -> bool {
        self.wants(Known::FolderCount) || self.wants(Known::FileCount)
    }

    pub(crate) fn multistatus<'a>(&'a self, ctx: Ctx<'a>, rows: usize) -> Multistatus<'a> {
        let multistatus = Multistatus::new(&self.columns, ctx, rows, self.minimal, self.names_only);
        let multistatus = if self.is_all {
            multistatus.hiding_missing()
        } else {
            multistatus
        };
        if self.needs_dead() {
            multistatus.listing_dead()
        } else {
            multistatus
        }
    }
}

fn depth_of(call: &Call) -> Result<Depth, DavError> {
    match call
        .parts
        .headers
        .get(DEPTH)
        .and_then(|value| value.to_str().ok())
    {
        Some(value) if value.trim() == "0" => Ok(Depth::Zero),
        Some(value) if value.trim() == "1" => Ok(Depth::One),
        _ => Err(DavError::finite_depth()),
    }
}

pub(crate) async fn handle(call: Call, body: Body) -> Result<Response, DavError> {
    let depth = depth_of(&call)?;
    let xml = read_xml(call.headers(), body).await?;
    let kind = propfind(xml.as_ref())?;
    let minimal = wants_minimal(call.headers());
    match call.route.area {
        Area::Files => {
            let plan = Plan::new(kind, file_defaults(), minimal);
            files(&call, depth, &plan).await
        }
        Area::Uploads => {
            let plan = Plan::new(kind, file_defaults(), minimal);
            chunking::propfind(&call, depth, &plan).await
        }
        Area::Trash => {
            let plan = Plan::new(kind, file_defaults(), minimal);
            trash::propfind(&call, depth, &plan).await
        }
        Area::Calendars | Area::AddressBooks => {
            let plan = Plan::new(kind, crate::cal::propfind::defaults(), minimal);
            crate::cal::propfind::run(&call, depth, &plan).await
        }
        Area::Root | Area::Principals => {
            let plan = Plan::new(kind, virtual_defaults(), minimal);
            virtual_resource(&call, &plan).await
        }
    }
}

async fn files(call: &Call, depth: Depth, plan: &Plan) -> Result<Response, DavError> {
    let segments = &call.route.segments;
    let entry = entry_at(call, segments).await?;
    let instance = call.dav.instance().await?;
    let usage = if plan.wants(Known::QuotaAvailable) && entry.node.is_dir {
        Some(call.cloud().files.usage(call.user_id()).await?)
    } else {
        None
    };
    let needs_children = entry.node.is_dir && (depth == Depth::One || plan.wants_counts());
    let children = if needs_children {
        call.cloud()
            .files
            .children(call.user_id(), entry.node.id)
            .await?
    } else {
        Vec::new()
    };
    let counts = needs_children.then(|| {
        let folders = children.iter().filter(|child| child.node.is_dir).count();
        (folders, children.len() - folders)
    });
    let shown: Vec<&Entry> = if depth == Depth::One {
        children.iter().collect()
    } else {
        Vec::new()
    };
    let dead = dead_properties(call, plan, &entry, &shown).await?;
    let locks = if plan.wants(Known::LockDiscovery) {
        lock_views(call, &entry, &shown).await?
    } else {
        Vec::new()
    };
    let ctx = Ctx::new(instance, usage).with_locks(&locks);
    let mut multistatus = plan.multistatus(ctx, shown.len() + 1);
    let prefix = call.route.parent_prefix();
    let name = call.route.segments.last().map_or("", String::as_str);
    multistatus.push(&FileRow {
        dead: dead_of(&dead, entry.node.id),
        entry: &entry,
        prefix: &prefix,
        name,
        counts,
    });
    let own_href = call.route.href();
    for child in shown {
        multistatus.push(&FileRow {
            dead: dead_of(&dead, child.node.id),
            entry: child,
            prefix: &own_href,
            name: &child.name,
            counts: None,
        });
    }
    Ok(multistatus.finish())
}

async fn lock_views(
    call: &Call,
    entry: &Entry,
    shown: &[&Entry],
) -> Result<Vec<LockView>, DavError> {
    let ids: Vec<i64> = shown.iter().map(|child| child.node.id).collect();
    let covering = call.cloud().locks.covering(entry.node.id, &ids).await?;
    if covering.is_empty() {
        return Ok(Vec::new());
    }
    let crumbs = call
        .cloud()
        .files
        .crumbs(call.user_id(), entry.node.id)
        .await?;
    let mut views = Vec::with_capacity(covering.len());
    for lock in &covering {
        let segments = lock_root_segments(call, entry, shown, &crumbs, lock.node_id);
        views.push(view(lock, root_href(call, &segments), call.user_id()));
    }
    Ok(views)
}

fn lock_root_segments(
    call: &Call,
    entry: &Entry,
    shown: &[&Entry],
    crumbs: &[Crumb],
    node_id: i64,
) -> Vec<String> {
    if node_id == entry.node.id {
        return call.route.segments.clone();
    }
    if let Some(child) = shown.iter().find(|child| child.node.id == node_id) {
        let mut segments = call.route.segments.clone();
        segments.push(child.name.clone());
        return segments;
    }
    crumbs
        .iter()
        .take_while(|crumb| crumb.id != node_id)
        .chain(crumbs.iter().find(|crumb| crumb.id == node_id))
        .filter(|crumb| !crumb.name.is_empty())
        .map(|crumb| crumb.name.clone())
        .collect()
}

async fn dead_properties(
    call: &Call,
    plan: &Plan,
    entry: &Entry,
    children: &[&Entry],
) -> Result<HashMap<i64, Vec<DeadProperty>>, DavError> {
    let mut grouped: HashMap<i64, Vec<DeadProperty>> = HashMap::new();
    if !plan.needs_dead() {
        return Ok(grouped);
    }
    let ids: Vec<i64> = std::iter::once(entry.node.id)
        .chain(children.iter().map(|child| child.node.id))
        .collect();
    for (id, property) in call
        .cloud()
        .properties
        .for_nodes(call.user_id(), &ids)
        .await?
    {
        grouped.entry(id).or_default().push(property);
    }
    Ok(grouped)
}

fn dead_of(dead: &HashMap<i64, Vec<DeadProperty>>, id: i64) -> &[DeadProperty] {
    dead.get(&id).map_or(NO_DEAD, Vec::as_slice)
}

async fn virtual_resource(call: &Call, plan: &Plan) -> Result<Response, DavError> {
    let instance = call.dav.instance().await?;
    let principal_href = format!(
        "/remote.php/dav/principals/users/{}/",
        crate::path::encode_path("", std::slice::from_ref(&call.user.username))
    );
    let href = if call.route.area == Area::Principals {
        principal_href.clone()
    } else {
        call.route.href()
    };
    let claims = match &call.dav.discovery {
        Some(discovery) if call.route.area == Area::Principals => {
            discovery.claims(&call.user, &call.parts).await
        }
        _ => Vec::new(),
    };
    let declared = crate::declared::declared(&claims, &call.user);
    let kind = if call.route.area == Area::Principals {
        Kind::Principal(&call.user.display_name, &declared)
    } else {
        Kind::Collection
    };
    let row = VirtualRow {
        href: &href,
        name: &call.user.username,
        kind,
        principal_href: &principal_href,
        email: call.user.email.as_deref(),
    };
    let mut multistatus = plan.multistatus(Ctx::new(instance, None), 1);
    multistatus.push(&row);
    Ok(multistatus.finish())
}
