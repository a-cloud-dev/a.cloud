use std::fmt::Write;

fn is_invalid(character: char) -> bool {
    (character < ' ' && !matches!(character, '\t' | '\n' | '\r'))
        || matches!(character, '\u{fffe}' | '\u{ffff}')
}

fn needs_escape(byte: u8) -> bool {
    matches!(byte, b'&' | b'<' | b'>' | b'"')
        || (byte < b' ' && !matches!(byte, b'\t' | b'\n' | b'\r'))
}

pub(crate) fn escape_into(out: &mut String, text: &str) {
    if !text.bytes().any(needs_escape) && !text.contains(['\u{fffe}', '\u{ffff}']) {
        out.push_str(text);
        return;
    }
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other if is_invalid(other) => out.push('\u{fffd}'),
            other => out.push(other),
        }
    }
}

pub(crate) fn open(out: &mut String, tag: &str) {
    out.push('<');
    out.push_str(tag);
    out.push('>');
}

pub(crate) fn close(out: &mut String, tag: &str) {
    out.push_str("</");
    out.push_str(tag);
    out.push('>');
}

pub(crate) fn text_element(out: &mut String, tag: &str, text: &str) {
    open(out, tag);
    escape_into(out, text);
    close(out, tag);
}

pub(crate) fn int_element(out: &mut String, tag: &str, value: i64) {
    open(out, tag);
    write!(out, "{value}").ok();
    close(out, tag);
}

pub(crate) fn raw_element(out: &mut String, tag: &str, markup: &str) {
    open(out, tag);
    out.push_str(markup);
    close(out, tag);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn escaped(text: &str) -> String {
        let mut out = String::new();
        escape_into(&mut out, text);
        out
    }

    #[test]
    fn escapes_markup_characters() {
        assert_eq!(escaped("a&b<c>d\"e"), "a&amp;b&lt;c&gt;d&quot;e");
    }

    #[test]
    fn replaces_characters_xml_forbids() {
        assert_eq!(
            escaped("a\u{0}b\u{1b}c\u{ffff}"),
            "a\u{fffd}b\u{fffd}c\u{fffd}"
        );
    }

    #[test]
    fn keeps_plain_and_unicode_text() {
        assert_eq!(escaped("Übung 日本 \t ok"), "Übung 日本 \t ok");
    }

    #[test]
    fn writes_integers() {
        let mut out = String::new();
        int_element(&mut out, "d:x", -3);
        assert_eq!(out, "<d:x>-3</d:x>");
    }
}
