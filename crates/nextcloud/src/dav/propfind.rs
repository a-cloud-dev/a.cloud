use std::collections::HashMap;

use acloud_base::only;
use acloud_files::locks::{self, Lock};
use acloud_files::properties::{self, Property};
use acloud_files::{Counts, Crumb, Entry, Of, Usage, Which, counts, find, paths, usage};
use axum::body::Body;
use axum::http::header::HeaderName;
use axum::response::Response;
use sqlx::PgConnection;

use crate::dav::chunking;
use crate::dav::error::DavError;
use crate::dav::files_row::{FileRow, NO_DEAD};
use crate::dav::locks::{LockView, root_href, view};
use crate::dav::path::{Area, encode_path};
use crate::dav::props::{Column, Known, Prop, all_known, columns, file_defaults, virtual_defaults};
use crate::dav::render::{Ctx, Multistatus, wants_minimal};
use crate::dav::resolve::all;
use crate::dav::rows::{Kind, VirtualRow};
use crate::dav::state::Call;
use crate::dav::trash;
use crate::dav::xml::request::{PropfindKind, propfind, read_xml};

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
        Area::Root | Area::Principals => {
            let plan = Plan::new(kind, virtual_defaults(), minimal);
            virtual_resource(&call, &plan).await
        }
    }
}

async fn files(call: &Call, depth: Depth, plan: &Plan) -> Result<Response, DavError> {
    let instance = call.dav.instance().await?;
    let found = gather(call, depth, plan).await?;
    let ctx = Ctx::new(instance, found.usage).with_locks(&found.locks);
    let mut multistatus = plan.multistatus(ctx, found.children.len() + 1);
    let prefix = call.route.parent_prefix();
    let name = call.route.segments.last().map_or("", String::as_str);
    multistatus.push(&FileRow {
        dead: dead_of(&found.dead, found.entry.node.id),
        entry: &found.entry,
        prefix: &prefix,
        name,
        counts: found.counts,
    });
    let own_href = call.route.href();
    for child in &found.children {
        multistatus.push(&FileRow {
            dead: dead_of(&found.dead, child.node.id),
            entry: child,
            prefix: &own_href,
            name: &child.name,
            counts: None,
        });
    }
    multistatus.finish()
}

struct Found {
    entry: Entry,
    children: Vec<Entry>,
    usage: Option<Usage>,
    counts: Option<Counts>,
    dead: HashMap<i64, Vec<Property>>,
    locks: Vec<LockView>,
}

async fn gather(call: &Call, depth: Depth, plan: &Plan) -> Result<Found, DavError> {
    let me = call.user_id();
    let ctx = call.ctx();
    let mut c = call.cloud().base.connection().await?;
    let entry = only(find(&mut c, &ctx, Which::Path(&call.route.segments)).await?)?;
    let id = entry.node.id;
    let is_dir = entry.node.is_dir;
    let mut found = Found {
        entry,
        children: Vec::new(),
        usage: None,
        counts: None,
        dead: HashMap::new(),
        locks: Vec::new(),
    };
    if is_dir && plan.wants(Known::QuotaAvailable) {
        found.usage = usage(&mut c, &[me]).await?.remove(&me);
    }
    if is_dir && plan.wants_counts() {
        found.counts = counts(&mut c, &ctx, &[id]).await?.remove(&id);
    }
    if is_dir && depth == Depth::One {
        found.children = all(&mut c, &ctx, Of::Folder(id)).await?;
    }
    let ids: Vec<i64> = std::iter::once(id)
        .chain(found.children.iter().map(|child| child.node.id))
        .collect();
    if plan.needs_dead() {
        found.dead = properties::list(&mut c, &ctx, &ids).await?;
    }
    if plan.wants(Known::LockDiscovery) {
        found.locks = lock_views(&mut c, call, &found, &ids).await?;
    }
    Ok(found)
}

async fn lock_views(
    c: &mut PgConnection,
    call: &Call,
    found: &Found,
    ids: &[i64],
) -> Result<Vec<LockView>, DavError> {
    let covering = locks::list(c, ids).await?;
    if covering.is_empty() {
        return Ok(Vec::new());
    }
    let id = found.entry.node.id;
    let crumbs = paths(c, &call.ctx(), &[id])
        .await?
        .remove(&id)
        .unwrap_or_default();
    Ok(covering
        .iter()
        .map(|lock| {
            let segments = lock_root_segments(call, found, &crumbs, lock);
            view(lock, root_href(call, &segments), call.user_id())
        })
        .collect())
}

fn lock_root_segments(call: &Call, found: &Found, crumbs: &[Crumb], lock: &Lock) -> Vec<String> {
    let node_id = lock.node_id;
    if node_id == found.entry.node.id {
        return call.route.segments.clone();
    }
    if let Some(child) = found.children.iter().find(|child| child.node.id == node_id) {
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

fn dead_of(dead: &HashMap<i64, Vec<Property>>, id: i64) -> &[Property] {
    dead.get(&id).map_or(NO_DEAD, Vec::as_slice)
}

fn principal_href(username: &str) -> String {
    let mut href = encode_path("/remote.php/dav/principals/users/", &[username.to_owned()]);
    href.push('/');
    href
}

async fn virtual_resource(call: &Call, plan: &Plan) -> Result<Response, DavError> {
    let instance = call.dav.instance().await?;
    let principal_href = principal_href(&call.user.username);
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
    let declared = crate::dav::declared::declared(&claims, &call.user);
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
    };
    let mut multistatus = plan.multistatus(Ctx::new(instance, None), 1);
    multistatus.push(&row);
    multistatus.finish()
}
