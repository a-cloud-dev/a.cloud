use acloud_ical::{Prop, escape, parse, unescape};

const SAMPLE: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nX-WR-CALNAME:Arbeit\r\nBEGIN:VEVENT\r\nUID:1\r\nDESCRIPTION:Eine sehr lange Zeile die ueber die Grenze von fuenfundsiebzig Zeichen\r\n  hinausgeht\r\nATTENDEE;CN=\"Doe; Jane\":mailto:j@example.org\r\nX-UNKNOWN;FOO=bar:keep me\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

#[test]
fn unchanged_content_renders_byte_for_byte() {
    let node = parse(SAMPLE).unwrap();
    assert_eq!(node.render(), SAMPLE);
}

#[test]
fn quoted_parameters_and_folded_values_are_read() {
    let node = parse(SAMPLE).unwrap();
    let event = node.nodes().next().unwrap();
    assert!(event.text("DESCRIPTION").unwrap().ends_with(" hinausgeht"));
    assert_eq!(
        event.get("ATTENDEE").unwrap().param("CN"),
        Some("Doe; Jane")
    );
}

#[test]
fn changed_lines_are_folded_and_the_rest_stays() {
    let mut node = parse(SAMPLE).unwrap();
    let long = "x".repeat(200);
    for event in node.nodes_mut() {
        event.replace(Prop::new("SUMMARY", &[], &long));
    }
    let text = node.render();
    let summary: Vec<&str> = text
        .lines()
        .skip_while(|line| !line.starts_with("SUMMARY"))
        .take_while(|line| line.starts_with("SUMMARY") || line.starts_with(' '))
        .collect();
    assert!(summary.len() > 2 && summary.iter().all(|line| line.len() <= 75));
    assert!(text.contains("X-UNKNOWN;FOO=bar:keep me"));
    assert_eq!(
        parse(&text)
            .unwrap()
            .nodes()
            .next()
            .unwrap()
            .text("SUMMARY")
            .unwrap(),
        long
    );
}

#[test]
fn broken_input_is_refused() {
    assert!(parse("BEGIN:VCALENDAR\r\nEND:VEVENT\r\n").is_err());
    assert!(parse("nonsense").is_err());
    assert!(parse("BEGIN:VCALENDAR\r\n").is_err());
}

#[test]
fn text_escaping_round_trips() {
    let raw = "a, b; c\nd \\ e";
    assert_eq!(unescape(&escape(raw)), raw);
}
