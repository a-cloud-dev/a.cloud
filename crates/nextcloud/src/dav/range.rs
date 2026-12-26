#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Span {
    Whole,
    Part { start: u64, end: u64 },
    Unsatisfiable,
}

pub(crate) fn parse(header: &str, size: u64) -> Span {
    let Some(spec) = header.trim().strip_prefix("bytes=") else {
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
        assert_eq!(parse("bytes=0-9", 100), Span::Part { start: 0, end: 9 });
        assert_eq!(parse("bytes=90-", 100), Span::Part { start: 90, end: 99 });
        assert_eq!(parse("bytes=-10", 100), Span::Part { start: 90, end: 99 });
    }

    #[test]
    fn clamps_to_the_file() {
        assert_eq!(
            parse("bytes=50-5000", 100),
            Span::Part { start: 50, end: 99 }
        );
        assert_eq!(parse("bytes=-5000", 100), Span::Part { start: 0, end: 99 });
    }

    #[test]
    fn flags_unsatisfiable_ranges() {
        assert_eq!(parse("bytes=100-", 100), Span::Unsatisfiable);
        assert_eq!(parse("bytes=0-0", 0), Span::Unsatisfiable);
        assert_eq!(parse("bytes=-0", 100), Span::Unsatisfiable);
    }

    #[test]
    fn ignores_what_it_cannot_serve() {
        assert_eq!(parse("bytes=0-1,5-6", 100), Span::Whole);
        assert_eq!(parse("items=0-1", 100), Span::Whole);
        assert_eq!(parse("bytes=9-3", 100), Span::Whole);
        assert_eq!(parse("bytes=a-b", 100), Span::Whole);
        assert_eq!(parse("bytes=-", 100), Span::Whole);
    }
}
