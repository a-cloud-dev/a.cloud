use acloud_core::hidden::{has_hidden, without_hidden};

#[test]
fn text_of_people_keeps_its_joiners_and_selectors() {
    for text in [
        "می\u{200c}خواهم",
        "क्\u{200d}ष",
        "👩\u{200d}💻 🏳\u{fe0f}\u{200d}🌈 ❤\u{fe0f}\u{200d}🔥",
        "1\u{fe0f}\u{20e3} and ❤\u{fe0f}",
    ] {
        assert!(!has_hidden(text), "{text}");
        assert_eq!(without_hidden(text), text);
    }
}

#[test]
fn joiners_and_selectors_in_runs_or_beside_nothing_are_hidden() {
    for (text, left) in [
        ("a\u{200d}\u{200c}\u{200d}b", "a\u{200d}b"),
        ("a\u{fe00}\u{fe01}\u{fe02}b", "a\u{fe00}b"),
        ("a \u{200c}b", "a b"),
        ("ab\u{200d}", "ab"),
        ("\u{fe0f}ab", "ab"),
        ("a\u{200b}\u{200d}\u{200b}b", "ab"),
    ] {
        assert!(has_hidden(text), "{text:?}");
        assert_eq!(without_hidden(text), left, "{text:?}");
    }
}

#[test]
fn controls_marks_fillers_and_tags_are_hidden() {
    for code in [
        0x00, 0x0A, 0x9B, 0xAD, 0x34F, 0x61C, 0x115F, 0x1160, 0x17B4, 0x180B, 0x200B, 0x200E,
        0x202E, 0x2060, 0x2064, 0x2066, 0x206F, 0x3164, 0xFEFF, 0xFFA0, 0xFFF9, 0x1BCA0, 0x1D173,
        0xE0001, 0xE0041, 0xE007F, 0xE0100, 0xE0FFF,
    ] {
        let text: String = ['a', char::from_u32(code).unwrap(), 'b'].iter().collect();
        assert!(has_hidden(&text), "{code:X}");
        assert_eq!(without_hidden(&text), "ab", "{code:X}");
    }
}
