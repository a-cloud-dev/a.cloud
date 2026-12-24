use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use quick_xml::reader::NsReader;

use crate::error::DavError;
use crate::xml::write::escape_into;

const MAX_DEPTH: usize = 48;

#[derive(Debug)]
pub(crate) enum Piece {
    Text(String),
    Child(usize),
}

#[derive(Debug, Default)]
pub(crate) struct Element {
    pub ns: String,
    pub name: String,
    pub text: String,
    pub children: Vec<Element>,
    pub pieces: Vec<Piece>,
}

impl Element {
    pub(crate) fn is(&self, ns: &str, name: &str) -> bool {
        self.ns == ns && self.name == name
    }

    pub(crate) fn find_all<'a>(&'a self, ns: &str, name: &str, out: &mut Vec<&'a Element>) {
        if self.is(ns, name) {
            out.push(self);
        }
        for child in &self.children {
            child.find_all(ns, name, out);
        }
    }

    pub(crate) fn write_inner(&self, out: &mut String) {
        for piece in &self.pieces {
            match piece {
                Piece::Text(text) => escape_into(out, text),
                Piece::Child(index) => self.children[*index].write_outer(out),
            }
        }
    }

    fn write_outer(&self, out: &mut String) {
        out.push('<');
        out.push_str(&self.name);
        out.push_str(" xmlns=\"");
        escape_into(out, &self.ns);
        if self.pieces.is_empty() {
            out.push_str("\"/>");
            return;
        }
        out.push_str("\">");
        self.write_inner(out);
        out.push_str("</");
        out.push_str(&self.name);
        out.push('>');
    }

    pub(crate) fn child(&self, ns: &str, name: &str) -> Option<&Element> {
        self.children.iter().find(|child| child.is(ns, name))
    }
}

fn malformed() -> DavError {
    DavError::bad_request("The request body is not well-formed XML")
}

fn open_element(
    resolved: &ResolveResult<'_>,
    start: &quick_xml::events::BytesStart<'_>,
) -> Result<Element, DavError> {
    let ns = match resolved {
        ResolveResult::Bound(namespace) => namespace.0.to_owned(),
        ResolveResult::Unbound => String::new(),
        ResolveResult::Unknown(_) => return Err(malformed()),
    };
    Ok(Element {
        ns,
        name: start.local_name().as_ref().to_owned(),
        ..Element::default()
    })
}

fn reference_char(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let digits = name.strip_prefix('#')?;
            let code = match digits.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => digits.parse().ok()?,
            };
            char::from_u32(code)
        }
    }
}

struct Builder {
    stack: Vec<Element>,
    root: Option<Element>,
}

impl Builder {
    fn finish_element(&mut self, element: Element) {
        match self.stack.last_mut() {
            Some(parent) => {
                parent.pieces.push(Piece::Child(parent.children.len()));
                parent.children.push(element);
            }
            None => self.root = Some(element),
        }
    }

    fn push_text(&mut self, text: &str) {
        if let Some(top) = self.stack.last_mut() {
            top.text.push_str(text);
            match top.pieces.last_mut() {
                Some(Piece::Text(existing)) => existing.push_str(text),
                _ => top.pieces.push(Piece::Text(text.to_owned())),
            }
        }
    }
}

pub(crate) fn parse(body: &str) -> Result<Option<Element>, DavError> {
    let mut reader = NsReader::from_str(body);
    let mut builder = Builder {
        stack: Vec::new(),
        root: None,
    };
    loop {
        let (resolved, event) = reader.read_resolved_event().map_err(|_| malformed())?;
        match event {
            Event::Start(start) => {
                let element = open_element(&resolved, &start)?;
                if builder.stack.len() >= MAX_DEPTH {
                    return Err(DavError::bad_request(
                        "The XML document is nested too deeply",
                    ));
                }
                builder.stack.push(element);
            }
            Event::Empty(start) => {
                let element = open_element(&resolved, &start)?;
                builder.finish_element(element);
            }
            Event::End(_) => {
                let element = builder.stack.pop().ok_or_else(malformed)?;
                builder.finish_element(element);
            }
            Event::Text(text) => builder.push_text(&text.xml10_content()),
            Event::CData(data) => builder.push_text(&data.into_inner()),
            Event::GeneralRef(reference) => {
                let character = reference_char(&reference.into_inner()).ok_or_else(malformed)?;
                builder.push_text(character.encode_utf8(&mut [0; 4]));
            }
            Event::DocType(_) => {
                return Err(DavError::bad_request("DTDs are not allowed"));
            }
            Event::Eof => break,
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) => {}
        }
    }
    if builder.stack.is_empty() {
        Ok(builder.root)
    } else {
        Err(malformed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_namespaces_regardless_of_prefix() {
        let xml = r#"<a:propfind xmlns:a="DAV:" xmlns:z="http://owncloud.org/ns"><a:prop><z:fileid/><a:getetag/></a:prop></a:propfind>"#;
        let root = parse(xml).unwrap().unwrap();
        assert!(root.is("DAV:", "propfind"));
        let prop = root.child("DAV:", "prop").unwrap();
        assert!(prop.children[0].is("http://owncloud.org/ns", "fileid"));
        assert!(prop.children[1].is("DAV:", "getetag"));
    }

    #[test]
    fn collects_text_and_references() {
        let root = parse(r#"<a xmlns="x">1 &amp; 2 &#65;<![CDATA[<z>]]></a>"#)
            .unwrap()
            .unwrap();
        assert_eq!(root.text, "1 & 2 A<z>");
    }

    #[test]
    fn inner_xml_round_trips_with_self_contained_namespaces() {
        let xml =
            r#"<a:p xmlns:a="DAV:" xmlns:b="urn:b">one <b:x y="1">t&amp;u</b:x> two<b:e/></a:p>"#;
        let root = parse(xml).unwrap().unwrap();
        let mut out = String::new();
        root.write_inner(&mut out);
        assert_eq!(
            out,
            r#"one <x xmlns="urn:b">t&amp;u</x> two<e xmlns="urn:b"/>"#
        );
        let again = parse(&format!(r#"<p xmlns="DAV:">{out}</p>"#))
            .unwrap()
            .unwrap();
        assert_eq!(again.children[0].ns, "urn:b");
    }

    #[test]
    fn empty_body_is_none() {
        assert!(parse("  ").unwrap().is_none());
    }

    #[test]
    fn rejects_dtd_and_unknown_entities() {
        assert!(parse("<!DOCTYPE a [<!ENTITY x \"y\">]><a>&x;</a>").is_err());
        assert!(parse("<a>&x;</a>").is_err());
    }

    #[test]
    fn rejects_unbalanced_and_unknown_prefix() {
        assert!(parse("<a><b></a>").is_err());
        assert!(parse("<a>").is_err());
        assert!(parse("<q:a/>").is_err());
    }

    #[test]
    fn caps_nesting_depth() {
        let deep = "<a>".repeat(200) + &"</a>".repeat(200);
        assert!(parse(&deep).is_err());
    }
}
