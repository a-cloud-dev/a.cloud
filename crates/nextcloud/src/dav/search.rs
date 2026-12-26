use acloud_base::Ask;
use acloud_files::{Entry, Of, Search, Timeline, View, Which, Within, find, list, whole};
use axum::body::Body;
use axum::response::Response;
use sqlx::PgConnection;

use crate::dav::error::DavError;
use crate::dav::path::{Area, Route, encode_segment};
use crate::dav::report::{collect, render};
use crate::dav::resolve::entry_at;
use crate::dav::state::Call;
use crate::dav::xml::condition::Sought;
use crate::dav::xml::request::{read_xml, search};

const FEW: usize = 100;
const MOST: usize = 1000;

pub(crate) async fn handle(call: Call, body: Body) -> Result<Response, DavError> {
    let xml = read_xml(call.headers(), body).await?;
    let query = search(xml.as_ref())?;
    let scope = scope(&call, query.scope.as_deref())?;
    let below = if scope.is_empty() {
        None
    } else {
        Some(entry_at(&call, &scope).await?.node.id)
    };
    let sought = &query.sought;
    let few = if is_timed(sought) { MOST } else { FEW };
    let limit = query.limit.unwrap_or(few);
    let mut c = call.cloud().base.connection().await?;
    let found = found(&mut c, &call, sought, below, limit).await?;
    let matches = collect(&mut c, &call, found, &scope).await?;
    drop(c);
    render(
        &call,
        &files_base(&call),
        &query.props,
        &matches,
        0,
        Some(limit.min(MOST)),
    )
    .await
}

fn scope(call: &Call, href: Option<&str>) -> Result<Vec<String>, DavError> {
    let Some(href) = href else {
        let is_files = call.route.area == Area::Files;
        return Ok(if is_files {
            call.route.segments.clone()
        } else {
            Vec::new()
        });
    };
    let path = href.trim_start_matches('/');
    let route = Route::parse(&format!("/remote.php/dav/{path}"))?;
    if route.area != Area::Files || !route.is_owned_by(&call.user) {
        return Err(DavError::not_found());
    }
    Ok(route.segments)
}

fn is_timed(sought: &Sought) -> bool {
    !(sought.types.is_empty() && sought.is_ever())
}

async fn found(
    c: &mut PgConnection,
    call: &Call,
    sought: &Sought,
    below: Option<i64>,
    limit: usize,
) -> Result<Vec<Entry>, DavError> {
    let ctx = call.ctx();
    match sought {
        Sought {
            id: Some(id),
            name: None,
            is_favorite: false,
            is_folder: false,
            ..
        } if !is_timed(sought) => Ok(find(c, &ctx, Which::Ids(&[*id])).await?),
        Sought {
            id: None,
            name: Some(name),
            is_favorite: false,
            ..
        } if sought.is_ever() => {
            let search = Search {
                text: name,
                within: Within::Everything,
                is_dir: sought.is_folder.then_some(true),
                types: &sought.types,
            };
            let most = if below.is_some() { MOST } else { limit };
            Ok(first(c, call, Of::Matching(&search), most).await?.0)
        }
        Sought {
            id: None,
            name: None,
            is_favorite: true,
            ..
        } if !is_timed(sought) => {
            let mut starred = whole(c, &ctx, Of::Starred).await?;
            starred.retain(|entry| entry.node.is_dir || !sought.is_folder);
            Ok(starred)
        }
        Sought {
            id: None,
            name: None,
            is_folder: false,
            ..
        } if is_timed(sought) => in_time(c, call, sought, below, limit).await,
        _ => Err(DavError::bad_request("This search is not supported")),
    }
}

async fn in_time(
    c: &mut PgConnection,
    call: &Call,
    sought: &Sought,
    below: Option<i64>,
    limit: usize,
) -> Result<Vec<Entry>, DavError> {
    if sought.spans.is_empty() {
        return Ok(Vec::new());
    }
    let timeline = Timeline {
        types: &sought.types,
        spans: &sought.spans,
        is_starred: sought.is_favorite,
        below,
    };
    let (found, has_more) = first(c, call, Of::Timeline(&timeline), limit).await?;
    if has_more && found.len() < limit {
        return Err(DavError::answer_too_large());
    }
    Ok(found)
}

async fn first(
    c: &mut PgConnection,
    call: &Call,
    of: Of<'_>,
    most: usize,
) -> Result<(Vec<Entry>, bool), DavError> {
    let ask = Ask::first(u16::try_from(most.min(MOST)).unwrap_or(u16::MAX));
    let page = list(c, &call.ctx(), of, &View::default(), &ask).await?;
    Ok((page.items, page.next.is_some()))
}

fn files_base(call: &Call) -> String {
    let mut base = String::from("/remote.php/dav/files/");
    encode_segment(&mut base, &call.user.username);
    base.push('/');
    base
}
