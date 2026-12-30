fn is_never_seen(c: char) -> bool {
    c.is_control()
        || matches!(
            u32::from(c),
            0x00AD
                | 0x034F
                | 0x061C
                | 0x115F
                | 0x1160
                | 0x17B4
                | 0x17B5
                | 0x180B..=0x180F
                | 0x200B
                | 0x200E
                | 0x200F
                | 0x202A..=0x202E
                | 0x2060..=0x206F
                | 0x3164
                | 0xFEFF
                | 0xFFA0
                | 0xFFF9..=0xFFFB
                | 0x1BCA0..=0x1BCA3
                | 0x1D173..=0x1D17A
                | 0xE0000..=0xE0FFF
        )
}

fn is_joiner(c: char) -> bool {
    matches!(c, '\u{200c}' | '\u{200d}')
}

fn is_selector(c: char) -> bool {
    matches!(c, '\u{fe00}'..='\u{fe0f}')
}

fn is_visible(c: char) -> bool {
    !(c.is_whitespace() || is_never_seen(c) || is_joiner(c) || is_selector(c))
}

fn stays(before: Option<char>, c: char, after: Option<char>) -> bool {
    if is_selector(c) {
        before.is_some_and(is_visible)
    } else if is_joiner(c) {
        before.is_some_and(|b| is_visible(b) || is_selector(b)) && after.is_some_and(is_visible)
    } else {
        !is_never_seen(c)
    }
}

pub fn without_hidden(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        if stays(kept.chars().next_back(), c, rest.peek().copied()) {
            kept.push(c);
        }
    }
    kept
}

pub fn has_hidden(text: &str) -> bool {
    without_hidden(text) != text
}
