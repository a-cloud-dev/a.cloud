use super::{Draft, File, Person, compose};
use crate::{Error, Letter, Result};

fn person(name: &str, address: &str) -> Person {
    Person {
        name: name.to_owned(),
        address: address.to_owned(),
    }
}

fn draft() -> Draft {
    Draft {
        to: vec![person("Ben", "ben@example.net")],
        bcc: vec![
            person("", "hidden@example.net"),
            person("", "ben@example.net"),
        ],
        subject: "Lunch\r\nBcc: all@example.net".to_owned(),
        text: "At noon?".to_owned(),
        files: vec![File {
            name: "invite.ics".to_owned(),
            media_type: "text/calendar; charset=utf-8; method=REQUEST".to_owned(),
            data: b"BEGIN:VCALENDAR".to_vec(),
            content_id: None,
        }],
        ..Draft::default()
    }
}

fn composed(draft: &Draft) -> Result<Letter> {
    compose(
        "cloud@example.org",
        &person("Ada", "ada@example.org"),
        draft,
    )
}

#[test]
fn a_message_comes_from_the_server_and_answers_reach_the_person() {
    let raw = String::from_utf8(composed(&draft()).unwrap().content).unwrap();

    for expected in [
        "From: \"Ada\" <cloud@example.org>",
        "Reply-To: \"Ada\" <ada@example.org>",
        "text/calendar; charset=utf-8; method=REQUEST",
    ] {
        assert!(raw.contains(expected), "{expected}: {raw}");
    }
}

#[test]
fn hidden_recipients_get_the_message_but_neither_they_nor_a_subject_add_a_header() {
    let letter = composed(&draft()).unwrap();

    let raw = String::from_utf8(letter.content).unwrap();

    assert_eq!(letter.recipients, ["ben@example.net", "hidden@example.net"]);
    assert!(!raw.contains("hidden@example.net"), "{raw}");
    assert!(!raw.contains("\r\nBcc:"), "{raw}");
}

#[test]
fn a_message_goes_to_at_least_one_and_at_most_a_hundred_people() {
    let crowd = Draft {
        cc: (0..100)
            .map(|n| person("", &format!("p{n}@example.net")))
            .collect(),
        ..draft()
    };

    assert!(matches!(composed(&crowd), Err(Error::Limit(_))));
    let nobody = composed(&Draft::default());
    assert!(matches!(nobody, Err(Error::Invalid(_))));
}
