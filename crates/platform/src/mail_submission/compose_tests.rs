use super::{Letter, Loaded, MailAddressee};
use acloud_core::capabilities::CapabilityError;

fn person(name: &str, address: &str) -> MailAddressee {
    MailAddressee {
        name: name.to_owned(),
        address: address.to_owned(),
    }
}

fn letter() -> Letter {
    Letter {
        sender: "cloud@example.org".to_owned(),
        author: person("Ada", "ada@example.org"),
        to: vec![person("Ben", "ben@example.net")],
        cc: Vec::new(),
        bcc: vec![
            person("", "hidden@example.net"),
            person("", "ben@example.net"),
        ],
        subject: "Lunch\r\nBcc: all@example.net".to_owned(),
        text: "At noon?".to_owned(),
        html: None,
        attachments: vec![Loaded {
            name: "invite.ics".to_owned(),
            media_type: "text/calendar; charset=utf-8; method=REQUEST".to_owned(),
            data: b"BEGIN:VCALENDAR".to_vec(),
            content_id: None,
        }],
    }
}

#[test]
fn a_message_comes_from_the_server_and_answers_reach_the_person() {
    let letter = letter();

    let raw = String::from_utf8(letter.build().unwrap()).unwrap();

    assert!(raw.contains("From: \"Ada\" <cloud@example.org>"), "{raw}");
    assert!(raw.contains("Reply-To: \"Ada\" <ada@example.org>"), "{raw}");
    assert!(
        raw.contains("text/calendar; charset=utf-8; method=REQUEST"),
        "{raw}"
    );
}

#[test]
fn hidden_recipients_get_the_message_but_are_not_named_in_it() {
    let letter = letter();

    let raw = String::from_utf8(letter.build().unwrap()).unwrap();

    assert_eq!(
        letter.recipients(),
        ["ben@example.net", "hidden@example.net"]
    );
    assert!(!raw.contains("hidden@example.net"), "{raw}");
}

#[test]
fn a_subject_cannot_add_a_header() {
    let raw = String::from_utf8(letter().build().unwrap()).unwrap();

    assert!(!raw.contains("\r\nBcc:"), "{raw}");
}

#[test]
fn a_message_to_more_than_a_hundred_people_is_refused() {
    let crowd = Letter {
        cc: (0..100)
            .map(|n| person("", &format!("p{n}@example.net")))
            .collect(),
        ..letter()
    };

    assert!(matches!(crowd.build(), Err(CapabilityError::Limit(_))));
}
