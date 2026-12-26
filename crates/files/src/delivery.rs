#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    Whole,
    Part { start: u64, end: u64 },
    Unsatisfiable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub mime: String,
    pub is_inline: bool,
}

pub fn unquote(tag: &str) -> &str {
    let tag = tag.trim();
    let tag = tag.strip_prefix("W/").unwrap_or(tag);
    tag.strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .unwrap_or(tag)
}

pub fn matches_any(tags: &str, etag: &str) -> bool {
    tags.split(',')
        .map(str::trim)
        .any(|tag| tag == "*" || unquote(tag) == etag)
}

pub fn shown(mime: &str, wants_download: bool) -> Shown {
    let essence = mime.split(';').next().unwrap_or_default();
    let essence = essence.trim().to_ascii_lowercase();
    if wants_download || !is_well_formed(&essence) || !is_safe_inline(&essence) {
        return Shown {
            mime: "application/octet-stream".to_owned(),
            is_inline: false,
        };
    }
    let mime = if essence.starts_with("text/") {
        "text/plain; charset=utf-8".to_owned()
    } else {
        essence
    };
    Shown {
        mime,
        is_inline: true,
    }
}

fn is_well_formed(essence: &str) -> bool {
    let is_name = |name: &str| {
        let mut bytes = name.bytes();
        bytes
            .next()
            .is_some_and(|first| first.is_ascii_alphanumeric())
            && bytes.all(|byte| byte.is_ascii_alphanumeric() || b"!#$&-^_.+".contains(&byte))
    };
    essence
        .split_once('/')
        .is_some_and(|(family, kind)| is_name(family) && is_name(kind))
}

fn is_safe_inline(essence: &str) -> bool {
    match essence {
        "image/svg+xml" => false,
        "application/pdf" => true,
        other => ["image/", "audio/", "video/", "text/"]
            .iter()
            .any(|family| other.starts_with(family)),
    }
}

pub fn span(range: &str, size: u64) -> Span {
    let Some(spec) = range.trim().strip_prefix("bytes=") else {
        return Span::Whole;
    };
    if spec.contains(',') {
        return Span::Whole;
    }
    let Some((first, last)) = spec.trim().split_once('-') else {
        return Span::Whole;
    };
    match (first.trim(), last.trim()) {
        ("", "") => Span::Whole,
        ("", suffix) => suffix_range(suffix, size),
        (first, last) => bounded_range(first, last, size),
    }
}

fn suffix_range(suffix: &str, size: u64) -> Span {
    let Ok(length) = suffix.parse::<u64>() else {
        return Span::Whole;
    };
    if length == 0 || size == 0 {
        return Span::Unsatisfiable;
    }
    Span::Part {
        start: size.saturating_sub(length),
        end: size - 1,
    }
}

fn bounded_range(first: &str, last: &str, size: u64) -> Span {
    let Ok(start) = first.parse::<u64>() else {
        return Span::Whole;
    };
    let end = if last.is_empty() {
        u64::MAX
    } else {
        match last.parse::<u64>() {
            Ok(end) => end,
            Err(_) => return Span::Whole,
        }
    };
    if end < start {
        return Span::Whole;
    }
    if start >= size {
        return Span::Unsatisfiable;
    }
    Span::Part {
        start,
        end: end.min(size - 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_three_forms() {
        assert_eq!(span("bytes=0-9", 100), Span::Part { start: 0, end: 9 });
        assert_eq!(span("bytes=90-", 100), Span::Part { start: 90, end: 99 });
        assert_eq!(span("bytes=-10", 100), Span::Part { start: 90, end: 99 });
    }

    #[test]
    fn clamps_to_the_file() {
        assert_eq!(
            span("bytes=50-5000", 100),
            Span::Part { start: 50, end: 99 }
        );
        assert_eq!(span("bytes=-5000", 100), Span::Part { start: 0, end: 99 });
    }

    #[test]
    fn flags_unsatisfiable_ranges() {
        assert_eq!(span("bytes=100-", 100), Span::Unsatisfiable);
        assert_eq!(span("bytes=0-0", 0), Span::Unsatisfiable);
        assert_eq!(span("bytes=-0", 100), Span::Unsatisfiable);
    }

    #[test]
    fn ignores_what_it_cannot_serve() {
        assert_eq!(span("bytes=0-1,5-6", 100), Span::Whole);
        assert_eq!(span("items=0-1", 100), Span::Whole);
        assert_eq!(span("bytes=9-3", 100), Span::Whole);
        assert_eq!(span("bytes=a-b", 100), Span::Whole);
        assert_eq!(span("bytes=-", 100), Span::Whole);
    }

    #[test]
    fn unquotes_strong_and_weak_tags() {
        assert_eq!(unquote("\"abc\""), "abc");
        assert_eq!(unquote("W/\"abc\""), "abc");
        assert_eq!(unquote(" abc "), "abc");
    }

    #[test]
    fn matches_lists_and_wildcards() {
        assert!(matches_any("\"a\", \"b\"", "b"));
        assert!(matches_any("*", "anything"));
        assert!(!matches_any("\"a\"", "b"));
    }

    #[test]
    fn only_safe_types_are_inline() {
        assert!(shown("image/png", false).is_inline);
        assert!(shown("application/pdf", false).is_inline);
        assert!(!shown("image/svg+xml", false).is_inline);
        assert!(!shown("Image/SVG+xml; charset=utf-8", false).is_inline);
        assert!(!shown("text/html", true).is_inline);
        assert_eq!(shown("text/html", false).mime, "text/plain; charset=utf-8");
        assert!(!shown("application/x-msdownload", false).is_inline);
    }

    #[test]
    fn a_type_that_is_not_well_formed_is_a_download() {
        let broken = [
            "text/",
            "image/",
            "image",
            "image/*",
            "image/png/x",
            "image/png,text/html",
            "image/png\r\nx-more: 1",
            "text/ht ml",
            "audio/m\u{f6}p3",
            "",
        ];
        for mime in broken {
            let download = Shown {
                mime: "application/octet-stream".to_owned(),
                is_inline: false,
            };
            assert_eq!(shown(mime, false), download, "{mime:?}");
        }
        assert!(shown("audio/x-m4a", false).is_inline);
        assert!(shown("image/vnd.adobe.photoshop", false).is_inline);
    }
}
