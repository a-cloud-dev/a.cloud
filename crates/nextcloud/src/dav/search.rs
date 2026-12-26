use acloud_base::Ask;
use acloud_files::{Of, Search, View, Within, list};
use axum::body::Body;
use axum::response::Response;

use crate::dav::error::DavError;
use crate::dav::path::{Area, encode_segment};
use crate::dav::report::{collect, render};
use crate::dav::resolve::all;
use crate::dav::state::Call;
use crate::dav::xml::request::{read_xml, search};

pub(crate) async fn handle(call: Call, body: Body) -> Result<Response, DavError> {
    let xml = read_xml(call.headers(), body).await?;
    let query = search(xml.as_ref())?;
    let mut c = call.cloud().base.connection().await?;
    let found = match (&query.term, query.favorite) {
        (_, true) => all(&mut c, &call.ctx(), Of::Starred).await?,
        (Some(term), false) if term.trim().is_empty() => Vec::new(),
        (Some(term), false) => {
            let search = Search {
                text: term,
                within: Within::Everything,
                is_dir: None,
                types: &[],
            };
            let ask = Ask::first(u16::try_from(query.limit).unwrap_or(u16::MAX));
            let of = Of::Matching(&search);
            list(&mut c, &call.ctx(), of, &View::default(), &ask)
                .await?
                .items
        }
        (None, false) => return Err(DavError::bad_request("The search has no term to look for")),
    };
    let scope: &[String] = if call.route.area == Area::Files {
        &call.route.segments
    } else {
        &[]
    };
    let matches = collect(&mut c, &call, found, scope).await?;
    drop(c);
    render(
        &call,
        &files_base(&call),
        &query.props,
        &matches,
        0,
        Some(query.limit),
    )
    .await
}

fn files_base(call: &Call) -> String {
    let mut base = String::from("/remote.php/dav/files/");
    encode_segment(&mut base, &call.user.username);
    base.push('/');
    base
}
