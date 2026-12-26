use acloud_files::{Entry, Of, whole};
use axum::body::Body;
use axum::response::Response;
use sqlx::PgConnection;

use crate::dav::error::DavError;
use crate::dav::files_row::{FileRow, NO_DEAD};
use crate::dav::path::{Area, encode_path};
use crate::dav::props::{Prop, columns, file_defaults};
use crate::dav::render::{Ctx, Multistatus, wants_minimal};
use crate::dav::resolve::{entry_at, entry_path, trails};
use crate::dav::state::Call;
use crate::dav::xml::request::{filter_files, read_xml};

pub(crate) async fn handle(call: Call, body: Body) -> Result<Response, DavError> {
    if call.route.area != Area::Files {
        return Err(DavError::unsupported_media(
            "Reports are only supported on files",
        ));
    }
    let xml = read_xml(call.headers(), body).await?;
    let filter = filter_files(xml.as_ref())?;
    if !filter.has_rules {
        return Err(DavError::bad_request(
            "Missing filter-rule block in request",
        ));
    }
    let target = entry_at(&call, &call.route.segments).await?;
    if !target.node.is_dir {
        return Err(DavError::unsupported_media(
            "The report target is not a collection",
        ));
    }
    let mut c = call.cloud().base.connection().await?;
    let found = if filter.favorite {
        whole(&mut c, &call.ctx(), Of::Starred).await?
    } else {
        Vec::new()
    };
    let matches = collect(&mut c, &call, found, &call.route.segments).await?;
    drop(c);
    let base = call.route.base.clone();
    render(
        &call,
        &base,
        &filter.props,
        &matches,
        filter.offset,
        filter.limit,
    )
    .await
}

pub(crate) async fn collect(
    c: &mut PgConnection,
    call: &Call,
    found: Vec<Entry>,
    scope: &[String],
) -> Result<Vec<(Entry, Vec<String>)>, DavError> {
    let trails = trails(c, &call.ctx(), &found).await?;
    Ok(found
        .into_iter()
        .map(|entry| {
            let path = entry_path(&trails, &entry);
            (entry, path)
        })
        .filter(|(_, path)| path.starts_with(scope))
        .collect())
}

pub(crate) async fn render(
    call: &Call,
    base: &str,
    requested: &[Prop],
    matches: &[(Entry, Vec<String>)],
    offset: usize,
    limit: Option<usize>,
) -> Result<Response, DavError> {
    let instance = call.dav.instance().await?;
    let props = if requested.is_empty() {
        file_defaults()
    } else {
        requested.to_vec()
    };
    let cols = columns(&props);
    let selected = matches
        .iter()
        .skip(offset)
        .take(limit.unwrap_or(usize::MAX));
    let ctx = Ctx::new(instance, None);
    let mut multistatus = Multistatus::new(
        &cols,
        ctx,
        matches.len(),
        wants_minimal(call.headers()),
        false,
    );
    for (entry, path) in selected {
        let (name, parents) = path
            .split_last()
            .map_or(("", &[][..]), |(name, parents)| (name.as_str(), parents));
        let mut prefix = encode_path(base, parents);
        if !parents.is_empty() {
            prefix.push('/');
        }
        multistatus.push(&FileRow {
            dead: NO_DEAD,
            entry,
            prefix: &prefix,
            name,
            counts: None,
        });
    }
    multistatus.finish()
}
