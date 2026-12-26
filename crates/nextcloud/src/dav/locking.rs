use acloud_base::Error;
use acloud_files::locks::{self, Lock, MAX_TIMEOUT, NewLock};
use acloud_files::{Clash, Condition, Put, To};
use axum::body::Body;
use axum::http::{HeaderName, HeaderValue, StatusCode, header};
use axum::response::Response;
use bytes::Bytes;
use futures_util::stream;

use crate::dav::error::DavError;
use crate::dav::headers::{plain, value};
use crate::dav::locks::write_active;
use crate::dav::props::NS_DAV;
use crate::dav::put::placed;
use crate::dav::resolve::{find, parent_dir, split_name};
use crate::dav::state::Call;
use crate::dav::xml::request::read_xml;
use crate::dav::xml::tree::Element;
use crate::dav::xml::write::escape_into;

const LOCK_TOKEN: HeaderName = HeaderName::from_static("lock-token");
const DEFAULT_TIMEOUT: i64 = 1800;

struct Request {
    is_exclusive: bool,
    owner_xml: String,
}

fn parse_request(root: &Element) -> Result<Request, DavError> {
    if !root.is(NS_DAV, "lockinfo") {
        return Err(DavError::bad_request("Expected a DAV:lockinfo request"));
    }
    let scope = root
        .child(NS_DAV, "lockscope")
        .ok_or_else(|| DavError::bad_request("The lock scope is missing"))?;
    let is_exclusive = scope.child(NS_DAV, "exclusive").is_some();
    if !is_exclusive && scope.child(NS_DAV, "shared").is_none() {
        return Err(DavError::bad_request(
            "The lock scope must be exclusive or shared",
        ));
    }
    let mut owner_xml = String::new();
    if let Some(owner) = root.child(NS_DAV, "owner") {
        owner_xml.push_str("<d:owner>");
        match owner.child(NS_DAV, "href") {
            Some(href) => {
                owner_xml.push_str("<d:href>");
                escape_into(&mut owner_xml, href.text.trim());
                owner_xml.push_str("</d:href>");
            }
            None => escape_into(&mut owner_xml, owner.text.trim()),
        }
        owner_xml.push_str("</d:owner>");
    }
    Ok(Request {
        is_exclusive,
        owner_xml,
    })
}

fn requested_timeout(call: &Call) -> i64 {
    call.header("timeout")
        .into_iter()
        .flat_map(|value| value.split(','))
        .find_map(|part| part.trim().strip_prefix("Second-")?.parse::<i64>().ok())
        .map_or(DEFAULT_TIMEOUT, |seconds| seconds.clamp(1, MAX_TIMEOUT))
}

fn is_infinite(call: &Call) -> Result<bool, DavError> {
    match call.header("depth").map(str::trim) {
        None | Some("infinity" | "Infinity") => Ok(true),
        Some("0") => Ok(false),
        Some(_) => Err(DavError::bad_request(
            "Locks only support Depth 0 and infinity",
        )),
    }
}

fn answer(call: &Call, lock: &Lock, status: StatusCode) -> Response {
    let root_href = crate::dav::locks::root_href(call, &call.route.segments);
    let mut body = String::with_capacity(640);
    body.push_str(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<d:prop xmlns:d=\"DAV:\"><d:lockdiscovery>",
    );
    write_active(lock, &root_href, true, &mut body);
    body.push_str("</d:lockdiscovery></d:prop>");
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/xml; charset=utf-8"),
    );
    headers.insert(LOCK_TOKEN, value(&format!("<{}>", lock.token)));
    response
}

async fn node_for_lock(call: &Call) -> Result<(i64, bool), DavError> {
    if let Some(entry) = find(call, &call.route.segments).await? {
        return Ok((entry.node.id, false));
    }
    let (parent_segments, name) = split_name(&call.route.segments)?;
    let parent = parent_dir(call, parent_segments).await?;
    let empty = stream::empty::<Result<Bytes, std::io::Error>>();
    let (blob, ()) = call.cloud().blobs.store(empty, None, ()).await?;
    let put = Put {
        to: To::Folder {
            id: parent.node.id,
            name,
            clash: Clash::Refuse,
        },
        blob: &blob,
        mtime: None,
        checksum: None,
        condition: Condition::None,
        draft: None,
    };
    let written = placed(call, &put).await?;
    Ok((written.entry.node.id, true))
}

async fn refresh(call: &Call) -> Result<Response, DavError> {
    if call.if_header.is_none() {
        return Err(DavError::bad_request(
            "A lock request needs a body or an If header",
        ));
    }
    let node_id = find(call, &call.route.segments)
        .await?
        .ok_or_else(|| DavError::precondition_failed("No matching lock token to refresh"))?
        .node
        .id;
    let mut tx = call.cloud().base.begin();
    let lock = locks::refresh(&mut tx, &call.ctx(), node_id, requested_timeout(call))
        .await?
        .ok_or_else(|| DavError::precondition_failed("No matching lock token to refresh"))?;
    tx.commit().await?;
    Ok(answer(call, &lock, StatusCode::OK))
}

pub(crate) async fn lock(call: Call, body: Body) -> Result<Response, DavError> {
    let xml = read_xml(call.headers(), body).await?;
    let Some(root) = xml else {
        return refresh(&call).await;
    };
    let request = parse_request(&root)?;
    let is_infinite = is_infinite(&call)?;
    let (node_id, is_new) = node_for_lock(&call).await?;
    let new = NewLock {
        node_id,
        is_exclusive: request.is_exclusive,
        is_infinite,
        owner_info: &request.owner_xml,
        timeout: requested_timeout(&call),
    };
    let mut tx = call.cloud().base.begin();
    let held = locks::lock(&mut tx, &call.ctx(), &new).await?;
    tx.commit().await?;
    let status = if is_new {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok(answer(&call, &held, status))
}

pub(crate) async fn unlock(call: &Call) -> Result<Response, DavError> {
    let raw = call
        .header("lock-token")
        .ok_or_else(|| DavError::bad_request("The Lock-Token header is required"))?;
    let token = raw.trim().trim_start_matches('<').trim_end_matches('>');
    let Some(entry) = find(call, &call.route.segments).await? else {
        return Err(DavError::conflict(
            "The lock token does not match the request URI",
        ));
    };
    let mut tx = call.cloud().base.begin();
    let released = locks::unlock(&mut tx, &call.ctx(), entry.node.id, Some(token)).await;
    tx.commit().await?;
    match released {
        Ok(true) => Ok(plain(StatusCode::NO_CONTENT)),
        Err(Error::Forbidden) => Err(DavError::forbidden(
            "Only the person who took the lock, the owner of the file, a manager or an administrator can unlock it",
        )),
        Ok(false) => Err(DavError::conflict(
            "The lock token does not match the request URI",
        )),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dav::xml::tree::parse;

    #[test]
    fn lock_requests_name_scope_and_owner() {
        let xml = r#"<d:lockinfo xmlns:d="DAV:"><d:lockscope><d:shared/></d:lockscope><d:locktype><d:write/></d:locktype><d:owner><d:href>http://x/me?a&amp;b</d:href></d:owner></d:lockinfo>"#;
        let request = parse_request(&parse(xml).unwrap().unwrap()).unwrap();
        assert!(!request.is_exclusive);
        assert_eq!(
            request.owner_xml,
            "<d:owner><d:href>http://x/me?a&amp;b</d:href></d:owner>"
        );
    }

    #[test]
    fn lock_requests_without_a_scope_are_refused() {
        let xml = r#"<d:lockinfo xmlns:d="DAV:"><d:locktype><d:write/></d:locktype></d:lockinfo>"#;
        assert!(parse_request(&parse(xml).unwrap().unwrap()).is_err());
        assert!(parse_request(&parse("<x/>").unwrap().unwrap()).is_err());
    }
}
