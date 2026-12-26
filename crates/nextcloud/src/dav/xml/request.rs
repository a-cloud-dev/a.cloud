use std::collections::HashSet;
use std::time::Duration;

use acloud_files::properties::MAX_VALUE_BYTES;
use axum::body::Body;
use axum::http::HeaderMap;
use axum::http::header::CONTENT_LENGTH;
use bytes::Bytes;
use futures_util::{Stream, StreamExt};

use crate::dav::error::DavError;
use crate::dav::props::{NS_DAV, NS_NC, NS_OC, Prop};
use crate::dav::xml::tree::{Element, parse};

pub(crate) const MAX_BODY: usize = 1024 * 1024;
const MAX_PROPS: usize = 200;

pub(crate) enum PropfindKind {
    All,
    Names,
    Props(Vec<Prop>),
}

pub(crate) enum Patch {
    Set {
        prop: Prop,
        text: String,
        xml: String,
    },
    Remove(Prop),
}

pub(crate) struct FilterFiles {
    pub favorite: bool,
    pub has_rules: bool,
    pub props: Vec<Prop>,
    pub limit: Option<usize>,
    pub offset: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Sought {
    Favorites,
    Name(String),
}

pub(crate) struct SearchQuery {
    pub sought: Sought,
    pub props: Vec<Prop>,
    pub limit: usize,
}

const DEFAULT_SEARCH_LIMIT: usize = 100;
const MAX_SEARCH_LIMIT: usize = 1000;

pub(crate) fn search(root: Option<&Element>) -> Result<SearchQuery, DavError> {
    let basic = root
        .filter(|root| root.is(NS_DAV, "searchrequest"))
        .and_then(|root| root.child(NS_DAV, "basicsearch"))
        .ok_or_else(|| DavError::bad_request("Expected a DAV:basicsearch request"))?;
    let sought = basic
        .child(NS_DAV, "where")
        .and_then(sought)
        .ok_or_else(|| DavError::bad_request("This search is not supported"))?;
    let limit = number_of(
        basic
            .child(NS_DAV, "limit")
            .and_then(|limit| limit.child(NS_DAV, "nresults")),
    );
    Ok(SearchQuery {
        sought,
        props: basic
            .child(NS_DAV, "select")
            .and_then(|select| select.child(NS_DAV, "prop"))
            .map(props_of)
            .transpose()?
            .unwrap_or_default(),
        limit: limit.unwrap_or(DEFAULT_SEARCH_LIMIT).min(MAX_SEARCH_LIMIT),
    })
}

fn sought(filter: &Element) -> Option<Sought> {
    let [condition] = filter.children.as_slice() else {
        return None;
    };
    let [prop] = condition.child(NS_DAV, "prop")?.children.as_slice() else {
        return None;
    };
    let literal = condition.child(NS_DAV, "literal")?.text.trim();
    if condition.is(NS_DAV, "eq") && prop.is(NS_OC, "favorite") {
        return matches!(literal, "yes" | "true" | "1").then_some(Sought::Favorites);
    }
    let is_name = condition.is(NS_DAV, "like") && prop.is(NS_DAV, "displayname");
    let name = literal.trim_matches('%').trim();
    (is_name && !name.is_empty()).then(|| Sought::Name(name.to_owned()))
}

const DRAIN_LIMIT: usize = 16 * 1024 * 1024;
const DRAIN_TIMEOUT: Duration = Duration::from_secs(5);

async fn drain_stream<S>(mut stream: S, already: usize)
where
    S: Stream<Item = Result<Bytes, axum::Error>> + Unpin,
{
    let skipped = async {
        let mut seen = already;
        while let Some(Ok(chunk)) = stream.next().await {
            seen += chunk.len();
            if seen > DRAIN_LIMIT {
                break;
            }
        }
    };
    let _ = tokio::time::timeout(DRAIN_TIMEOUT, skipped).await;
}

pub(crate) async fn refuse(body: Body, error: DavError) -> DavError {
    drain_stream(body.into_data_stream(), 0).await;
    error
}

fn too_large(limit: usize) -> DavError {
    DavError::payload_too_large(format!(
        "The request body is larger than {} KiB",
        limit / 1024
    ))
}

pub(crate) async fn read_limited(
    headers: &HeaderMap,
    body: Body,
    limit: usize,
) -> Result<Vec<u8>, DavError> {
    let declared = headers
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok());
    if declared.is_some_and(|length| length > limit) {
        return Err(refuse(body, too_large(limit)).await);
    }
    let mut stream = body.into_data_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk =
            chunk.map_err(|_| DavError::bad_request("The request body could not be read"))?;
        if bytes.len() + chunk.len() > limit {
            let seen = bytes.len() + chunk.len();
            drain_stream(stream, seen).await;
            return Err(too_large(limit));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub(crate) async fn read_xml(headers: &HeaderMap, body: Body) -> Result<Option<Element>, DavError> {
    let bytes = read_limited(headers, body, MAX_BODY).await?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| DavError::bad_request("The request body is not UTF-8"))?;
    parse(text)
}

fn too_many_props() -> DavError {
    DavError::bad_request(format!(
        "At most {MAX_PROPS} properties fit into one request"
    ))
}

fn props_of(element: &Element) -> Result<Vec<Prop>, DavError> {
    let mut seen = HashSet::new();
    let mut props = Vec::new();
    for child in &element.children {
        if !seen.insert((&*child.ns, child.name.as_str())) {
            continue;
        }
        if props.len() == MAX_PROPS {
            return Err(too_many_props());
        }
        props.push(Prop::from_name(&child.ns, &child.name));
    }
    Ok(props)
}

pub(crate) fn propfind(root: Option<&Element>) -> Result<PropfindKind, DavError> {
    let Some(root) = root else {
        return Ok(PropfindKind::All);
    };
    if !root.is(NS_DAV, "propfind") {
        return Err(DavError::bad_request("Expected a DAV:propfind request"));
    }
    if let Some(prop) = root.child(NS_DAV, "prop") {
        return Ok(PropfindKind::Props(props_of(prop)?));
    }
    if root.child(NS_DAV, "propname").is_some() {
        return Ok(PropfindKind::Names);
    }
    Ok(PropfindKind::All)
}

pub(crate) fn proppatch(root: Option<&Element>) -> Result<Vec<Patch>, DavError> {
    let root = root
        .filter(|root| root.is(NS_DAV, "propertyupdate"))
        .ok_or_else(|| DavError::bad_request("Expected a DAV:propertyupdate request"))?;
    let mut patches = Vec::new();
    for action in &root.children {
        let is_set = action.is(NS_DAV, "set");
        if !is_set && !action.is(NS_DAV, "remove") {
            continue;
        }
        let Some(prop) = action.child(NS_DAV, "prop") else {
            continue;
        };
        for child in &prop.children {
            if patches.len() == MAX_PROPS {
                return Err(too_many_props());
            }
            let name = Prop::from_name(&child.ns, &child.name);
            patches.push(if is_set {
                let mut xml = String::new();
                child.write_inner(&mut xml, MAX_VALUE_BYTES);
                Patch::Set {
                    prop: name,
                    text: child.text.trim().to_owned(),
                    xml,
                }
            } else {
                Patch::Remove(name)
            });
        }
    }
    Ok(patches)
}

fn number_of(element: Option<&Element>) -> Option<usize> {
    element.and_then(|found| found.text.trim().parse().ok())
}

pub(crate) fn filter_files(root: Option<&Element>) -> Result<FilterFiles, DavError> {
    let root = root
        .filter(|root| root.is(NS_OC, "filter-files"))
        .ok_or_else(|| DavError::not_implemented("Only oc:filter-files reports are supported"))?;
    let rules = root.child(NS_OC, "filter-rules");
    let favorite = rules
        .and_then(|rules| rules.child(NS_OC, "favorite"))
        .is_some_and(|rule| rule.text.trim() == "1");
    let limit = root.child(NS_DAV, "limit");
    Ok(FilterFiles {
        favorite,
        has_rules: rules.is_some_and(|rules| !rules.children.is_empty()),
        props: root
            .child(NS_DAV, "prop")
            .map(props_of)
            .transpose()?
            .unwrap_or_default(),
        limit: number_of(limit.and_then(|limit| limit.child(NS_DAV, "nresults"))),
        offset: number_of(limit.and_then(|limit| limit.child(NS_NC, "firstresult"))).unwrap_or(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dav::props::Known;

    fn parsed(xml: &str) -> Option<Element> {
        parse(xml).unwrap()
    }

    #[test]
    fn empty_propfind_means_all() {
        assert!(matches!(propfind(None).unwrap(), PropfindKind::All));
    }

    #[test]
    fn propfind_lists_requested_props() {
        let root = parsed(
            r#"<d:propfind xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:prop><d:getetag/><oc:id/><oc:nothing/></d:prop></d:propfind>"#,
        );
        let PropfindKind::Props(props) = propfind(root.as_ref()).unwrap() else {
            panic!("expected props");
        };
        assert_eq!(props.len(), 3);
        assert!(props[0].is(Known::ETag));
        assert!(props[1].is(Known::Id));
        assert!(matches!(props[2], Prop::Unknown { .. }));
    }

    fn asking(names: impl Iterator<Item = usize>) -> Option<Element> {
        let names: String = names.map(|index| format!("<p{index}/>")).collect();
        parsed(&format!(
            r#"<d:propfind xmlns:d="DAV:"><d:prop>{names}</d:prop></d:propfind>"#
        ))
    }

    #[test]
    fn wanted_props_are_named_once_and_at_most_200() {
        let kind = propfind(asking((0..1000).map(|index| index % 200)).as_ref()).unwrap();
        assert!(matches!(kind, PropfindKind::Props(props) if props.len() == 200));
        assert!(propfind(asking(0..201).as_ref()).is_err());
    }

    #[test]
    fn a_patch_names_at_most_200_props() {
        let patch = |count: usize| {
            parsed(&format!(
                r#"<d:propertyupdate xmlns:d="DAV:"><d:set><d:prop>{}</d:prop></d:set></d:propertyupdate>"#,
                r#"<p xmlns="urn:x">v</p>"#.repeat(count)
            ))
        };
        assert_eq!(proppatch(patch(200).as_ref()).unwrap().len(), 200);
        assert!(proppatch(patch(201).as_ref()).is_err());
    }

    #[test]
    fn propname_and_allprop_are_recognised() {
        let names = parsed(r#"<d:propfind xmlns:d="DAV:"><d:propname/></d:propfind>"#);
        assert!(matches!(
            propfind(names.as_ref()).unwrap(),
            PropfindKind::Names
        ));
        let all = parsed(r#"<d:propfind xmlns:d="DAV:"><d:allprop/></d:propfind>"#);
        assert!(matches!(propfind(all.as_ref()).unwrap(), PropfindKind::All));
    }

    #[test]
    fn wrong_root_is_a_bad_request() {
        let root = parsed(r#"<d:other xmlns:d="DAV:"/>"#);
        assert!(propfind(root.as_ref()).is_err());
    }

    #[test]
    fn proppatch_collects_set_and_remove() {
        let root = parsed(
            r#"<d:propertyupdate xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns">
                <d:set><d:prop><oc:favorite>1</oc:favorite></d:prop></d:set>
                <d:remove><d:prop><oc:favorite/></d:prop></d:remove></d:propertyupdate>"#,
        );
        let patches = proppatch(root.as_ref()).unwrap();
        assert!(
            matches!(&patches[0], Patch::Set { prop, text, .. } if prop.is(Known::Favorite) && text == "1")
        );
        assert!(matches!(&patches[1], Patch::Remove(prop) if prop.is(Known::Favorite)));
    }

    #[test]
    fn search_reads_term_limit_and_props() {
        let root = parsed(
            r#"<d:searchrequest xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:basicsearch><d:select><d:prop><d:getetag/></d:prop></d:select>
            <d:from><d:scope><d:href>/files/alice</d:href><d:depth>infinity</d:depth></d:scope></d:from>
            <d:where><d:like><d:prop><d:displayname/></d:prop><d:literal>%report%</d:literal></d:like></d:where>
            <d:limit><d:nresults>7</d:nresults></d:limit></d:basicsearch></d:searchrequest>"#,
        );
        let query = search(root.as_ref()).unwrap();
        assert_eq!(query.sought, Sought::Name("report".to_owned()));
        assert_eq!((query.limit, query.props.len()), (7, 1));
    }

    #[test]
    fn search_detects_favorite_conditions() {
        let root = parsed(
            r#"<d:searchrequest xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:basicsearch><d:where><d:eq><d:prop><oc:favorite/></d:prop><d:literal>yes</d:literal></d:eq></d:where></d:basicsearch></d:searchrequest>"#,
        );
        assert_eq!(search(root.as_ref()).unwrap().sought, Sought::Favorites);
        assert!(search(parsed("<x/>").as_ref()).is_err());
    }

    #[test]
    fn filter_files_reads_favorite_rule() {
        let root = parsed(
            r#"<oc:filter-files xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><oc:filter-rules><oc:favorite>1</oc:favorite></oc:filter-rules><d:prop><d:getetag/></d:prop></oc:filter-files>"#,
        );
        let filter = filter_files(root.as_ref()).unwrap();
        assert!(filter.favorite && filter.has_rules);
        assert_eq!(filter.props.len(), 1);
        assert_eq!(filter.limit, None);
    }

    #[test]
    fn filter_files_reads_paging_and_flags_empty_rules() {
        let root = parsed(
            r#"<oc:filter-files xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns" xmlns:nc="http://nextcloud.org/ns"><oc:filter-rules/><d:limit><d:nresults>5</d:nresults><nc:firstresult>2</nc:firstresult></d:limit></oc:filter-files>"#,
        );
        let filter = filter_files(root.as_ref()).unwrap();
        assert!(!filter.has_rules);
        assert_eq!((filter.limit, filter.offset), (Some(5), 2));
    }
}
