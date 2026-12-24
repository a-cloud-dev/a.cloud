use crate::error::DavError;
use crate::props::{NS_CARD, NS_DAV, Prop};
use crate::xml::tree::Element;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Match {
    Contains,
    Equals,
    StartsWith,
    EndsWith,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CardFilter {
    pub property: String,
    pub text: Option<(Match, String)>,
    pub is_negated: bool,
}

pub(crate) enum Report {
    Multiget {
        props: Vec<Prop>,
        hrefs: Vec<String>,
    },
    Sync {
        props: Vec<Prop>,
        token: String,
    },
    CardQuery {
        props: Vec<Prop>,
        filters: Vec<CardFilter>,
        needs_all: bool,
        limit: Option<usize>,
    },
}

fn props_of(root: &Element) -> Vec<Prop> {
    root.child(NS_DAV, "prop")
        .map(|prop| {
            prop.children
                .iter()
                .map(|child| Prop::from_name(&child.ns, &child.name))
                .collect()
        })
        .unwrap_or_default()
}

fn bad(message: &str) -> DavError {
    DavError::bad_request(message.to_owned())
}

fn match_kind(text: &Element) -> Match {
    match text.attr("match-type") {
        Some("equals") => Match::Equals,
        Some("starts-with") => Match::StartsWith,
        Some("ends-with") => Match::EndsWith,
        _ => Match::Contains,
    }
}

fn card_filter(element: &Element) -> Option<CardFilter> {
    let property = element.attr("name")?.to_uppercase();
    let matcher = element.child(NS_CARD, "text-match");
    let is_negated = matcher.and_then(|text| text.attr("negate-condition")) == Some("yes");
    Some(CardFilter {
        property,
        text: matcher.map(|text| (match_kind(text), text.text.trim().to_lowercase())),
        is_negated,
    })
}

fn card_query(root: &Element) -> Report {
    let filter = root.child(NS_CARD, "filter");
    let filters = filter
        .map(|filter| {
            filter
                .children
                .iter()
                .filter(|child| child.is(NS_CARD, "prop-filter"))
                .filter_map(card_filter)
                .collect()
        })
        .unwrap_or_default();
    let limit = root
        .child(NS_CARD, "limit")
        .and_then(|limit| limit.child(NS_CARD, "nresults"))
        .and_then(|count| count.text.trim().parse().ok());
    Report::CardQuery {
        props: props_of(root),
        filters,
        needs_all: filter.and_then(|filter| filter.attr("test")) == Some("allof"),
        limit,
    }
}

pub(crate) fn parse(root: Option<&Element>) -> Result<Report, DavError> {
    let root = root.ok_or_else(|| bad("The report needs a body"))?;
    if root.is(NS_CARD, "addressbook-query") {
        return Ok(card_query(root));
    }
    if root.is(NS_CARD, "addressbook-multiget") {
        let hrefs = root
            .children
            .iter()
            .filter(|child| child.is(NS_DAV, "href"))
            .map(|href| href.text.trim().to_owned())
            .collect();
        return Ok(Report::Multiget {
            props: props_of(root),
            hrefs,
        });
    }
    if root.is(NS_DAV, "sync-collection") {
        let token = root
            .child(NS_DAV, "sync-token")
            .map(|token| token.text.trim().to_owned())
            .unwrap_or_default();
        return Ok(Report::Sync {
            props: props_of(root),
            token,
        });
    }
    Err(DavError::not_implemented("This report is not supported"))
}

fn text_matches(kind: Match, wanted: &str, value: &str) -> bool {
    let value = value.to_lowercase();
    match kind {
        Match::Contains => value.contains(wanted),
        Match::Equals => value == wanted,
        Match::StartsWith => value.starts_with(wanted),
        Match::EndsWith => value.ends_with(wanted),
    }
}

fn filter_holds(filter: &CardFilter, values: &[String]) -> bool {
    let found = match &filter.text {
        Some((kind, wanted)) => values
            .iter()
            .any(|value| text_matches(*kind, wanted, value)),
        None => !values.is_empty(),
    };
    found != filter.is_negated
}

pub(crate) fn card_matches(data: &str, filters: &[CardFilter], needs_all: bool) -> bool {
    if filters.is_empty() {
        return true;
    }
    let holds = |filter: &CardFilter| {
        let values = acloud_core::collections::vcard::values_of(data, &filter.property);
        filter_holds(filter, &values)
    };
    if needs_all {
        filters.iter().all(holds)
    } else {
        filters.iter().any(holds)
    }
}

pub(crate) fn search_term(filters: &[CardFilter], needs_all: bool) -> Option<String> {
    let usable = |filter: &CardFilter| match &filter.text {
        Some((Match::Contains, text)) if !filter.is_negated && !text.is_empty() => {
            Some(text.clone())
        }
        _ => None,
    };
    match filters {
        [only] => usable(only),
        many if needs_all => many.iter().find_map(usable),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml::tree::parse as parse_xml;

    fn report(xml: &str) -> Report {
        parse(parse_xml(xml).unwrap().as_ref()).unwrap()
    }

    #[test]
    fn multiget_and_sync_bodies() {
        let multi = report(
            r#"<c:addressbook-multiget xmlns:c="urn:ietf:params:xml:ns:carddav" xmlns:d="DAV:"><d:prop><d:getetag/></d:prop><d:href>/a.vcf</d:href><d:href> /b.vcf </d:href></c:addressbook-multiget>"#,
        );
        let Report::Multiget { hrefs, .. } = multi else {
            panic!("wrong report");
        };
        assert_eq!(hrefs, ["/a.vcf", "/b.vcf"]);
        let sync = report(
            r#"<d:sync-collection xmlns:d="DAV:"><d:sync-token>http://sabre.io/ns/sync/3</d:sync-token><d:sync-level>1</d:sync-level><d:prop><d:getetag/></d:prop></d:sync-collection>"#,
        );
        let Report::Sync { token, .. } = sync else {
            panic!("wrong report");
        };
        assert_eq!(token, "http://sabre.io/ns/sync/3");
        assert!(parse(parse_xml("<x/>").unwrap().as_ref()).is_err());
    }

    const CARD: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:1\r\nFN:Ada Lovelace\r\nEMAIL:ada@example.org\r\nEND:VCARD\r\n";

    #[test]
    fn card_filters_match_by_property_and_type() {
        let found = report(
            r#"<c:addressbook-query xmlns:c="urn:ietf:params:xml:ns:carddav" xmlns:d="DAV:"><d:prop><d:getetag/></d:prop><c:filter test="allof"><c:prop-filter name="FN"><c:text-match match-type="starts-with">ada</c:text-match></c:prop-filter><c:prop-filter name="EMAIL"><c:text-match>example</c:text-match></c:prop-filter></c:filter><c:limit><c:nresults>5</c:nresults></c:limit></c:addressbook-query>"#,
        );
        let Report::CardQuery {
            filters,
            needs_all,
            limit,
            ..
        } = found
        else {
            panic!("wrong report");
        };
        assert!(needs_all && limit == Some(5) && filters.len() == 2);
        assert!(card_matches(CARD, &filters, true));
        assert!(!card_matches(
            &CARD.replace("ada@", "bob@"),
            &[
                filters[0].clone(),
                CardFilter {
                    text: Some((Match::Equals, "ada@example.org".into())),
                    ..filters[1].clone()
                }
            ],
            true
        ));
        let negated = CardFilter {
            property: "FN".into(),
            text: Some((Match::Contains, "grace".into())),
            is_negated: true,
        };
        assert!(card_matches(CARD, &[negated], false));
        let exists = CardFilter {
            property: "TEL".into(),
            text: None,
            is_negated: false,
        };
        assert!(!card_matches(CARD, &[exists], false));
        assert_eq!(search_term(&filters, true).as_deref(), Some("example"));
        assert_eq!(search_term(&filters, false), None);
    }
}
