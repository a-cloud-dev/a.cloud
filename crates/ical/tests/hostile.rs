#![expect(clippy::unwrap_used)]

use acloud_ical::{
    Error, MAX_DEPTH, MAX_FEED_LINES, MAX_LINES, Node, card, escape, parse, parse_feed, parse_root,
};

const EVENT: &str = include_str!("fixtures/apple_monthly.ics");
const CARD: &str = include_str!("fixtures/apple_v3.vcf");
const MUTATIONS: usize = 4_000;

fn calendar(body: &str) -> String {
    format!("BEGIN:VCALENDAR\r\n{body}END:VCALENDAR\r\n")
}

fn vcard(body: &str) -> Node {
    parse_root(&format!("BEGIN:VCARD\r\n{body}END:VCARD\r\n"), "VCARD").unwrap()
}

fn nested(depth: usize) -> String {
    let inner = depth - 1;
    calendar(&("BEGIN:X\r\n".repeat(inner) + &"END:X\r\n".repeat(inner)))
}

#[test]
fn the_line_limits_hold_exactly_and_differ_for_feeds() {
    let filled = |lines: usize| calendar(&"X:1\r\n".repeat(lines - 2));
    assert!(parse(&filled(MAX_LINES)).is_ok());
    assert_eq!(parse(&filled(MAX_LINES + 1)), Err(Error::TooManyLines));
    assert!(parse_feed(&filled(MAX_FEED_LINES)).is_ok());
    assert_eq!(
        parse_feed(&filled(MAX_FEED_LINES + 1)),
        Err(Error::TooManyLines)
    );
}

#[test]
fn folded_and_empty_lines_do_not_count_towards_the_limit() {
    let folded = calendar(&format!("X:1\r\n{}", " 2\r\n\r\n".repeat(MAX_LINES)));
    let root = parse(&folded).unwrap();
    assert_eq!(root.get("X").unwrap().value.len(), MAX_LINES + 1);
}

#[test]
fn nesting_stops_at_the_depth_limit() {
    assert!(parse(&nested(MAX_DEPTH)).is_ok());
    assert_eq!(parse(&nested(MAX_DEPTH + 1)), Err(Error::TooDeep));
    assert_eq!(
        parse_feed(&"BEGIN:X\r\n".repeat(MAX_FEED_LINES)),
        Err(Error::TooDeep)
    );
}

#[test]
fn one_huge_line_is_read_and_written_unchanged() {
    let text = calendar(&format!(
        "DESCRIPTION{}:{}\r\n",
        ";A=\"b;c:d\"".repeat(100_000),
        "x".repeat(4 * 1024 * 1024)
    ));
    let root = parse(&text).unwrap();
    assert_eq!(root.get("DESCRIPTION").unwrap().params.len(), 100_000);
    assert_eq!(root.render(), text);
}

#[test]
fn a_card_with_very_many_labels_keeps_each_once() {
    let labels: Vec<String> = (0..150_000).map(|number| number.to_string()).collect();
    let list = labels.join(",");
    let found = card::labels(&vcard(&format!("CATEGORIES:{list},{list}\r\n")));
    assert_eq!(found, labels);
}

#[test]
fn broken_encoding_is_an_error_or_kept_but_never_a_panic() {
    let latin: Vec<u8> = calendar("SUMMARY:M?nchen\r\n")
        .bytes()
        .map(|byte| if byte == b'?' { 0xFC } else { byte })
        .collect();
    let lossy = parse(&String::from_utf8_lossy(&latin)).unwrap();
    assert_eq!(lossy.text("SUMMARY").as_deref(), Some("M\u{fffd}nchen"));
    let split = [
        b"BEGIN:VCALENDAR\r\nSUMMARY:M\xC3\r\n ".as_slice(),
        b"\xBCnchen\r\nEND:VCALENDAR\r\n",
    ]
    .concat();
    let torn = parse(&String::from_utf8_lossy(&split)).unwrap();
    assert_eq!(
        torn.text("SUMMARY").as_deref(),
        Some("M\u{fffd}\u{fffd}nchen")
    );
    let odd = calendar("SUMMARY:a\0b\rc\u{2028}\\\r\n");
    assert_eq!(parse(&odd).unwrap().render(), odd);
    assert_eq!(
        parse(&format!("\u{feff}{EVENT}")),
        Err(Error::OutsideComponent)
    );
}

#[test]
fn an_endless_recurrence_is_kept_as_text_and_not_expanded() {
    for rule in [
        "FREQ=SECONDLY",
        "FREQ=SECONDLY;INTERVAL=0",
        "FREQ=SECONDLY;COUNT=99999999999999999999",
        "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30",
    ] {
        let text = calendar(&format!(
            "BEGIN:VEVENT\r\nUID:1\r\nDTSTART:20260310T090000Z\r\nRRULE:{rule}\r\nEND:VEVENT\r\n"
        ));
        let root = parse(&text).unwrap();
        assert_eq!(
            root.nodes().next().unwrap().get("RRULE").unwrap().value,
            rule
        );
        assert_eq!(root.render(), text);
    }
}

#[test]
fn every_kind_of_broken_structure_has_its_own_error() {
    for (text, error) in [
        ("", Error::Incomplete),
        ("BEGIN:VCALENDAR\r\n", Error::Incomplete),
        ("BEGIN:VCARD\r\nEND:VCARD\r\n", Error::Incomplete),
        ("END:VCALENDAR\r\n", Error::EndWithoutBegin),
        ("BEGIN:VCALENDAR\r\nEND:VEVENT\r\n", Error::MismatchedEnd),
        ("BEGIN:VCALENDAR\r\nnothing\r\n", Error::NoColon),
        ("BEGIN:VCALENDAR\r\nA;B=\"c:d\r\n", Error::NoColon),
        ("BEGIN:VCALENDAR\r\n:value\r\n", Error::NoName),
        ("VERSION:2.0\r\n", Error::OutsideComponent),
    ] {
        assert_eq!(parse(text), Err(error), "{text:?}");
    }
    let twice = calendar("") + &calendar("");
    assert_eq!(parse(&twice), Err(Error::TooDeep));
}

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(limit).unwrap()).unwrap()
    }
}

fn mutate(text: &str, random: &mut Random) -> String {
    const PIECES: [&str; 12] = [
        "\r\n",
        "\n",
        "\r",
        " ",
        ":",
        ";",
        "\"",
        "\\",
        ",",
        "BEGIN:VEVENT\r\n",
        "END:VCARD\r\n",
        "\u{1F600}",
    ];
    let mut bytes = text.as_bytes().to_vec();
    for _ in 0..=random.below(6) {
        let at = random.below(bytes.len());
        let until = (at + random.below(40)).min(bytes.len());
        match random.below(3) {
            0 => drop(bytes.drain(at..until)),
            1 => bytes[at] = u8::try_from(random.below(256)).unwrap(),
            _ => {
                let piece = PIECES[random.below(PIECES.len())];
                drop(bytes.splice(at..at, piece.bytes()));
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[test]
fn damaged_files_never_panic_and_what_is_accepted_survives_a_round_trip() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut accepted = 0;
    for (source, root) in [(EVENT, "VCALENDAR"), (CARD, "VCARD")] {
        for _ in 0..MUTATIONS {
            let text = mutate(source, &mut random);
            let Ok(node) = parse_root(&text, root) else {
                continue;
            };
            accepted += 1;
            assert_eq!(parse_root(&node.render(), root).as_ref(), Ok(&node));
            let fields = card::fields(&node);
            let _ = (card::photo(&node), escape(&fields.full_name));
        }
    }
    assert!(
        accepted > 100,
        "only {accepted} damaged files were accepted"
    );
}
