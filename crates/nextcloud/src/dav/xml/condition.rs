use jiff::Timestamp;

use crate::dav::props::{NS_DAV, NS_NC, NS_OC};
use crate::dav::xml::tree::Element;

const MAX_SPANS: usize = 200;
const CAPTURED_AT: &str = "metadata-photos-original_date_time";
const EVER: Span = (i64::MIN, i64::MAX);

type Span = (i64, i64);

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Sought {
    pub id: Option<i64>,
    pub name: Option<String>,
    pub types: Vec<String>,
    pub spans: Vec<Span>,
    pub is_favorite: bool,
    pub is_folder: bool,
}

impl Sought {
    pub(crate) fn is_ever(&self) -> bool {
        self.spans == [EVER]
    }

    fn add(&mut self, condition: &Element) -> Option<()> {
        if condition.is(NS_DAV, "and") {
            return condition.children.iter().try_for_each(|one| self.add(one));
        }
        if condition.is(NS_DAV, "is-collection") {
            self.is_folder = true;
            return Some(());
        }
        if let Some(types) = types_of(condition) {
            return put(&mut self.types, types, Vec::is_empty);
        }
        if let Some(spans) = spans_of(condition) {
            self.spans = both(&self.spans, &spans)?;
            return Some(());
        }
        let (prop, literal) = compared(condition)?;
        if condition.is(NS_DAV, "like") && prop.is(NS_DAV, "displayname") {
            let name = literal.trim_matches('%').trim();
            let name = (!name.is_empty()).then(|| name.to_owned());
            return put(&mut self.name, Some(name?), Option::is_none);
        }
        if !condition.is(NS_DAV, "eq") {
            return None;
        }
        if prop.is(NS_OC, "favorite") && matches!(literal, "yes" | "true" | "1") {
            self.is_favorite = true;
            return Some(());
        }
        let id = literal.parse().ok().filter(|_| prop.is(NS_OC, "fileid"));
        put(&mut self.id, Some(id?), Option::is_none)
    }
}

pub(crate) fn sought(filter: &Element) -> Option<Sought> {
    let mut sought = Sought {
        id: None,
        name: None,
        types: Vec::new(),
        spans: vec![EVER],
        is_favorite: false,
        is_folder: false,
    };
    if filter.children.is_empty() {
        return None;
    }
    filter.children.iter().try_for_each(|one| sought.add(one))?;
    Some(sought)
}

fn put<T>(place: &mut T, value: T, is_free: fn(&T) -> bool) -> Option<()> {
    is_free(place).then(|| *place = value)
}

fn compared(condition: &Element) -> Option<(&Element, &str)> {
    let [prop] = condition.child(NS_DAV, "prop")?.children.as_slice() else {
        return None;
    };
    Some((prop, condition.child(NS_DAV, "literal")?.text.trim()))
}

fn types_of(condition: &Element) -> Option<Vec<String>> {
    if condition.is(NS_DAV, "or") && !condition.children.is_empty() {
        let each = condition.children.iter().map(types_of);
        return Some(each.collect::<Option<Vec<_>>>()?.concat());
    }
    let (prop, literal) = compared(condition)?;
    let is_like = condition.is(NS_DAV, "like");
    if !prop.is(NS_DAV, "getcontenttype") || !(is_like || condition.is(NS_DAV, "eq")) {
        return None;
    }
    let major = literal.strip_suffix("/%").filter(|_| is_like);
    let one = major.map_or_else(|| literal.to_owned(), |major| format!("{major}/*"));
    let is_plain = !one.contains('%') && one.split('/').count() == 2;
    is_plain.then(|| vec![one])
}

fn spans_of(condition: &Element) -> Option<Vec<Span>> {
    let mut each = condition.children.iter();
    if condition.is(NS_DAV, "and") {
        return each.try_fold(vec![EVER], |known, one| both(&known, &spans_of(one)?));
    }
    if condition.is(NS_DAV, "or") && !condition.children.is_empty() {
        return joined(each.map(spans_of).collect::<Option<Vec<_>>>()?.concat());
    }
    if condition.is(NS_DAV, "not") {
        let [inner] = condition.children.as_slice() else {
            return None;
        };
        return is_defined(inner).map(|is_defined| when(!is_defined));
    }
    if let Some(is_defined) = is_defined(condition) {
        return Some(when(is_defined));
    }
    let (prop, literal) = compared(condition)?;
    let span = span_of(condition, moment(literal)?)?;
    if prop.is(NS_NC, CAPTURED_AT) {
        return Some(Vec::new());
    }
    prop.is(NS_DAV, "getlastmodified").then(|| vec![span])
}

fn when(is_so: bool) -> Vec<Span> {
    if is_so { vec![EVER] } else { Vec::new() }
}

fn is_defined(condition: &Element) -> Option<bool> {
    let condition = Some(condition).filter(|one| one.is(NS_DAV, "is-defined"))?;
    let [prop] = condition.child(NS_DAV, "prop")?.children.as_slice() else {
        return None;
    };
    if prop.is(NS_NC, CAPTURED_AT) {
        return Some(false);
    }
    prop.is(NS_DAV, "getlastmodified").then_some(true)
}

fn span_of(condition: &Element, at: i64) -> Option<Span> {
    let (first, last) = EVER;
    match condition.name.as_str() {
        _ if *condition.ns != *NS_DAV => None,
        "lt" => Some((first, at.saturating_sub(1))),
        "lte" => Some((first, at)),
        "gt" => Some((at.saturating_add(1), last)),
        "gte" => Some((at, last)),
        "eq" => Some((at, at)),
        _ => None,
    }
}

fn moment(literal: &str) -> Option<i64> {
    let seconds = literal.parse().ok();
    seconds.or_else(|| Some(literal.parse::<Timestamp>().ok()?.as_second()))
}

fn both(left: &[Span], right: &[Span]) -> Option<Vec<Span>> {
    let shared = left.iter().flat_map(|a| {
        let overlap = right.iter().map(move |b| (a.0.max(b.0), a.1.min(b.1)));
        overlap.filter(|(first, last)| first <= last)
    });
    joined(shared.collect())
}

fn joined(mut spans: Vec<Span>) -> Option<Vec<Span>> {
    spans.sort_unstable();
    let mut merged: Vec<Span> = Vec::new();
    for (first, last) in spans {
        match merged.last_mut() {
            Some(before) if first <= before.1.saturating_add(1) => before.1 = before.1.max(last),
            _ => merged.push((first, last)),
        }
    }
    (merged.len() <= MAX_SPANS).then_some(merged)
}

#[cfg(test)]
mod tests {
    use super::{EVER, Sought, sought};
    use crate::dav::xml::tree::parse;

    fn read(conditions: &str) -> Option<Sought> {
        let body = format!(
            r#"<d:where xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns" xmlns:nc="http://nextcloud.org/ns">{conditions}</d:where>"#
        );
        sought(&parse(&body).unwrap().unwrap())
    }

    fn compare(how: &str, prop: &str, literal: &str) -> String {
        format!("<d:{how}><d:prop><{prop}/></d:prop><d:literal>{literal}</d:literal></d:{how}>")
    }

    fn spans(conditions: &str) -> Option<Vec<(i64, i64)>> {
        read(conditions).map(|sought| sought.spans)
    }

    #[test]
    fn moments_are_seconds_or_dates_with_an_offset() {
        for (literal, second) in [
            ("1700000000", 1_700_000_000),
            ("-1", -1),
            ("2023-11-14T22:13:20Z", 1_700_000_000),
            ("2023-11-14T23:13:20+01:00", 1_700_000_000),
            ("0001-01-01T00:00:00Z", -62_135_596_800),
        ] {
            let read = spans(&compare("eq", "d:getlastmodified", literal));
            assert_eq!(read, Some(vec![(second, second)]), "{literal}");
        }
        assert_eq!(
            spans(&compare("eq", "d:getlastmodified", "yesterday")),
            None
        );
    }

    #[test]
    fn times_are_cut_and_joined_as_the_conditions_say() {
        let at = |how, second| compare(how, "d:getlastmodified", second);
        let days = format!(
            "<d:or><d:and>{}{}</d:and><d:and>{}{}</d:and></d:or>",
            at("gte", "10"),
            at("lt", "20"),
            at("gt", "29"),
            at("lte", "40"),
        );
        assert_eq!(spans(&days), Some(vec![(10, 19), (30, 40)]));
        let cut = format!("<d:and>{days}{}</d:and>", at("lte", "35"));
        assert_eq!(spans(&cut), Some(vec![(10, 19), (30, 35)]));
        let none = format!("<d:and>{}{}</d:and>", at("lt", "5"), at("gt", "5"));
        assert_eq!(spans(&none), Some(Vec::new()));
    }

    #[test]
    fn no_file_has_a_date_of_capture() {
        let captured = "nc:metadata-photos-original_date_time";
        let defined = format!("<d:is-defined><d:prop><{captured}/></d:prop></d:is-defined>");
        let missing = format!(
            "<d:or><d:not>{defined}</d:not>{}</d:or>",
            compare("lte", captured, "0")
        );
        assert_eq!(spans(&compare("gte", captured, "0")), Some(Vec::new()));
        assert_eq!(spans(&defined), Some(Vec::new()));
        assert_eq!(spans(&missing), Some(vec![EVER]));
    }

    #[test]
    fn a_condition_that_cannot_be_answered_exactly_is_none() {
        let name = compare("like", "d:displayname", "%a%");
        for conditions in [
            String::new(),
            compare("eq", "oc:owner-id", "alice"),
            compare("eq", "oc:favorite", "0"),
            compare("eq", "oc:fileid", "x"),
            compare("like", "d:displayname", "%"),
            compare("like", "d:getcontenttype", "%"),
            compare("lt", "oc:size", "7"),
            format!("<d:not>{name}</d:not>"),
            format!("<d:or>{name}{}</d:or>", compare("eq", "oc:fileid", "7")),
            format!("{name}{name}"),
        ] {
            assert_eq!(read(&conditions), None, "{conditions}");
        }
    }

    #[test]
    fn a_body_full_of_spans_is_refused() {
        let many: String = (0..201)
            .map(|day| compare("eq", "d:getlastmodified", &(day * 10).to_string()))
            .collect();
        assert_eq!(spans(&format!("<d:or>{many}</d:or>")), None);
    }
}
