use crate::dav::error::DavError;
use crate::dav::locks::Subject;
use crate::dav::path::{Area, parse_destination};
use acloud_files::delivery::unquote;

enum Condition {
    Token(String),
    Etag(String),
}

struct Term {
    is_negated: bool,
    condition: Condition,
}

struct List {
    tag: Option<String>,
    terms: Vec<Term>,
}

pub(crate) struct IfHeader {
    lists: Vec<List>,
}

fn malformed() -> DavError {
    DavError::bad_request("The If header is malformed")
}

struct Cursor<'a> {
    rest: &'a str,
}

impl<'a> Cursor<'a> {
    fn skip_space(&mut self) {
        self.rest = self.rest.trim_start();
    }

    fn take_until(&mut self, close: char) -> Result<&'a str, DavError> {
        let end = self.rest.find(close).ok_or_else(malformed)?;
        let inner = &self.rest[..end];
        self.rest = &self.rest[end + close.len_utf8()..];
        Ok(inner)
    }

    fn eat(&mut self, expected: char) -> bool {
        match self.rest.strip_prefix(expected) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }
}

fn parse_list(cursor: &mut Cursor<'_>, tag: Option<String>) -> Result<List, DavError> {
    let mut terms = Vec::new();
    loop {
        cursor.skip_space();
        if cursor.eat(')') {
            break;
        }
        let is_negated = match cursor.rest.strip_prefix("Not") {
            Some(rest) => {
                cursor.rest = rest;
                cursor.skip_space();
                true
            }
            None => false,
        };
        let condition = if cursor.eat('<') {
            Condition::Token(cursor.take_until('>')?.trim().to_owned())
        } else if cursor.eat('[') {
            Condition::Etag(unquote(cursor.take_until(']')?).to_owned())
        } else {
            return Err(malformed());
        };
        terms.push(Term {
            is_negated,
            condition,
        });
    }
    if terms.is_empty() {
        return Err(malformed());
    }
    Ok(List { tag, terms })
}

impl IfHeader {
    pub(crate) fn read(value: &[u8]) -> Result<Self, DavError> {
        Self::parse(std::str::from_utf8(value).map_err(|_| malformed())?)
    }

    fn parse(value: &str) -> Result<Self, DavError> {
        let mut cursor = Cursor { rest: value };
        let mut lists = Vec::new();
        let mut tag: Option<String> = None;
        loop {
            cursor.skip_space();
            if cursor.rest.is_empty() {
                break;
            }
            if cursor.eat('<') {
                tag = Some(cursor.take_until('>')?.trim().to_owned());
            } else if cursor.eat('(') {
                lists.push(parse_list(&mut cursor, tag.clone())?);
            } else {
                return Err(malformed());
            }
        }
        if lists.is_empty() {
            return Err(malformed());
        }
        Ok(Self { lists })
    }

    pub(crate) fn tokens(&self) -> Vec<String> {
        self.lists
            .iter()
            .flat_map(|list| &list.terms)
            .filter_map(|term| match &term.condition {
                Condition::Token(token) => Some(token.clone()),
                Condition::Etag(_) => None,
            })
            .collect()
    }

    pub(crate) fn token_checks(
        &self,
        subjects: &[Subject],
        host: Option<&str>,
    ) -> Vec<(Vec<String>, String)> {
        self.lists
            .iter()
            .filter_map(|list| subject_of(list, subjects, host).map(|subject| (list, subject)))
            .flat_map(|(list, subject)| {
                list.terms
                    .iter()
                    .filter_map(move |term| match &term.condition {
                        Condition::Token(token) => Some((subject.segments.clone(), token.clone())),
                        Condition::Etag(_) => None,
                    })
            })
            .collect()
    }

    pub(crate) fn holds(
        &self,
        subjects: &[Subject],
        is_live: &dyn Fn(&str, &[String]) -> bool,
        host: Option<&str>,
    ) -> bool {
        self.lists.iter().any(|list| {
            let subject = subject_of(list, subjects, host);
            let subject = subject.as_ref();
            list.terms.iter().all(|term| {
                let value = match &term.condition {
                    Condition::Token(token) => {
                        subject.is_some_and(|subject| is_live(token, &subject.segments))
                    }
                    Condition::Etag(etag) => subject
                        .is_some_and(|subject| subject.etag.as_deref() == Some(etag.as_str())),
                };
                value != term.is_negated
            })
        })
    }
}

fn subject_of(list: &List, subjects: &[Subject], host: Option<&str>) -> Option<Subject> {
    let Some(tag) = &list.tag else {
        return subjects.first().cloned();
    };
    let route = parse_destination(tag, host)
        .ok()
        .filter(|route| route.area == Area::Files)?;
    let known = subjects
        .iter()
        .find(|subject| subject.segments == route.segments);
    Some(
        known
            .cloned()
            .unwrap_or_else(|| Subject::new(&route.segments, None)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subject(parts: &[&str], etag: Option<&str>) -> Subject {
        let segments: Vec<String> = parts.iter().map(|part| (*part).to_owned()).collect();
        Subject::new(&segments, etag)
    }

    fn live(token: &str, _: &[String]) -> bool {
        token == "opaquelocktoken:live"
    }

    #[test]
    fn parses_tagged_and_untagged_lists() {
        let header = IfHeader::parse(
            "<http://h/remote.php/dav/files/a/x> ([\"e1\"] Not <DAV:no-lock>) (<opaquelocktoken:live>)",
        )
        .unwrap();
        assert_eq!(header.lists.len(), 2);
        assert_eq!(header.tokens(), ["DAV:no-lock", "opaquelocktoken:live"]);
    }

    #[test]
    fn rejects_malformed_headers() {
        for bad in ["", "garbage", "(", "()", "(<a", "([x)"] {
            assert!(IfHeader::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn etags_and_tokens_are_evaluated_per_list() {
        let subjects = [subject(&["x"], Some("abc"))];
        let holds = |text: &str| {
            IfHeader::parse(text)
                .unwrap()
                .holds(&subjects, &live, Some("h"))
        };
        assert!(holds("([\"abc\"])"));
        assert!(!holds("([\"zzz\"])"));
        assert!(holds("([\"zzz\"]) (<opaquelocktoken:live>)"));
        assert!(!holds("(<opaquelocktoken:dead>)"));
        assert!(holds("(Not <opaquelocktoken:dead>)"));
        assert!(!holds("(<opaquelocktoken:live> [\"zzz\"])"));
        assert!(holds("(<opaquelocktoken:live> [W/\"abc\"])"));
        assert!(holds("(Not <DAV:no-lock> <opaquelocktoken:live>)"));
    }

    #[test]
    fn tagged_lists_address_their_own_resource() {
        let subjects = [subject(&["src"], Some("s")), subject(&["dst"], Some("d"))];
        let header = IfHeader::parse("</remote.php/dav/files/a/dst> ([\"d\"])").unwrap();
        assert!(header.holds(&subjects, &live, None));
        let wrong = IfHeader::parse("</remote.php/dav/files/a/dst> ([\"s\"])").unwrap();
        assert!(!wrong.holds(&subjects, &live, None));
        let elsewhere = IfHeader::parse("</remote.php/dav/files/a/other> ([\"d\"])").unwrap();
        assert!(!elsewhere.holds(&subjects, &live, None));
        let ancestor =
            IfHeader::parse("</remote.php/dav/files/a/dir/> (<opaquelocktoken:live>)").unwrap();
        assert!(ancestor.holds(&subjects, &live, None));
    }
}
