use acloud_core::Error;
use acloud_core::calendar::Update;
use acloud_core::calendar::{EventPatch, Scope};
use acloud_core::collections::Kind;
use acloud_core::files::Condition;
use sqlx::PgPool;

use crate::common::{user, world};

pub(crate) const BERLIN: &str = "BEGIN:VTIMEZONE\r\nTZID:Europe/Berlin\r\nX-LIC-LOCATION:Europe/Berlin\r\nBEGIN:DAYLIGHT\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\nTZNAME:CEST\r\nDTSTART:19700329T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\r\nEND:DAYLIGHT\r\nBEGIN:STANDARD\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nTZNAME:CET\r\nDTSTART:19701025T030000\r\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";

pub(crate) fn series(extra: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Apple Inc.//iOS 18//EN\r\nX-WR-CALNAME:Arbeit\r\nCALSCALE:GREGORIAN\r\n{BERLIN}BEGIN:VEVENT\r\nUID:series-1\r\nDTSTAMP:20260101T000000Z\r\nSEQUENCE:0\r\nDTSTART;TZID=Europe/Berlin:20260302T090000\r\nDTEND;TZID=Europe/Berlin:20260302T100000\r\nRRULE:FREQ=WEEKLY;BYDAY=MO;COUNT=10\r\nSUMMARY:Teambesprechung M\u{fc}nchen\r\nLOCATION:Stra\u{df}e 5\r\nORGANIZER;CN=Anna:mailto:anna@example.org\r\nATTENDEE;CN=Bob;PARTSTAT=ACCEPTED;RSVP=TRUE;X-NUM-GUESTS=2:mailto:bob@example.org\r\nX-APPLE-STRUCTURED-LOCATION;VALUE=URI;X-TITLE=Haus:geo:48.1,11.5\r\nX-CUSTOM-FLAG:keep-me\r\nBEGIN:VALARM\r\nX-WR-ALARMUID:ALARM-1\r\nACTION:AUDIO\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\nBEGIN:VALARM\r\nACTION:EMAIL\r\nTRIGGER;VALUE=DATE-TIME:20260301T080000Z\r\nEND:VALARM\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

pub(crate) fn logical_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in text.split("\r\n").filter(|line| !line.is_empty()) {
        match (line.strip_prefix(' '), lines.last_mut()) {
            (Some(rest), Some(last)) => last.push_str(rest),
            _ => lines.push(line.to_owned()),
        }
    }
    lines
}

pub(crate) fn patch(json: serde_json::Value) -> EventPatch {
    serde_json::from_value(json).unwrap()
}

pub(crate) struct Setup {
    pub(crate) world: crate::common::World,
    pub(crate) alice: i64,
}

pub(crate) async fn setup(db: PgPool, data: &str) -> Setup {
    let world = world(db);
    let alice = user(&world, "alice").await;
    world
        .cloud
        .collections
        .put(
            alice,
            Kind::Calendar,
            "personal",
            "series-1.ics",
            data,
            Condition::None,
        )
        .await
        .unwrap();
    Setup { world, alice }
}

pub(crate) async fn stored(setup: &Setup, uri: &str) -> String {
    setup
        .world
        .cloud
        .collections
        .object(setup.alice, Kind::Calendar, "personal", uri)
        .await
        .unwrap()
        .data
}

pub(crate) fn update<'a>(
    scope: Scope,
    recurrence_id: Option<&'a str>,
    patch: &'a EventPatch,
    sequence: i64,
) -> Update<'a> {
    Update {
        scope,
        recurrence_id,
        patch,
        rules: None,
        move_to: None,
        expected_sequence: sequence,
    }
}

#[sqlx::test]
async fn an_edit_from_the_web_changes_only_what_was_changed(db: PgPool) {
    let setup = setup(db, &series("")).await;
    let before = logical_lines(&stored(&setup, "series-1.ics").await);
    let edit = patch(serde_json::json!({ "title": "Neuer Titel" }));
    let changes = setup
        .world
        .cloud
        .calendars
        .update(
            setup.alice,
            "personal",
            "series-1",
            update(Scope::All, None, &edit, 0),
        )
        .await
        .unwrap()
        .changes;
    assert_eq!(
        changes[0].after.as_ref().unwrap().fields.title,
        "Neuer Titel"
    );
    assert_eq!(changes[0].after.as_ref().unwrap().sequence, 1);
    let after = logical_lines(&stored(&setup, "series-1.ics").await);
    let volatile = ["SUMMARY", "SEQUENCE", "DTSTAMP", "LAST-MODIFIED"];
    let kept = |lines: &[String]| {
        lines
            .iter()
            .filter(|line| {
                !volatile
                    .iter()
                    .any(|name| line.starts_with(&format!("{name}:")))
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(
        kept(&before),
        kept(&after),
        "every other line, the alarms, attendees, the unknown properties and the time zone stay"
    );
    assert!(after.contains(&"SUMMARY:Neuer Titel".to_owned()));
    assert!(after.iter().any(|line| {
        line.starts_with("ATTENDEE;CN=Bob;PARTSTAT=ACCEPTED;RSVP=TRUE;X-NUM-GUESTS=2:")
    }));
}

#[sqlx::test]
async fn changing_one_attendee_or_alert_keeps_the_others_untouched(db: PgPool) {
    let setup = setup(db, &series("")).await;
    let current = setup
        .world
        .cloud
        .calendars
        .event(setup.alice, "personal", "series-1")
        .await
        .unwrap();
    assert_eq!(current.fields.alerts.len(), 1);
    let mut people = current.fields.participants.clone();
    people
        .get_mut("bob@example.org")
        .unwrap()
        .participation_status = acloud_core::calendar::ParticipationStatus::Declined;
    let edit = patch(
        serde_json::json!({ "participants": people, "alerts": [{ "minutesBefore": 15 }, { "minutesBefore": 60 }] }),
    );
    setup
        .world
        .cloud
        .calendars
        .update(
            setup.alice,
            "personal",
            "series-1",
            update(Scope::All, None, &edit, 0),
        )
        .await
        .unwrap();
    let text = stored(&setup, "series-1.ics").await;
    let lines = logical_lines(&text);
    assert!(lines.iter().any(|line| {
        line.starts_with("ATTENDEE;CN=Bob;PARTSTAT=DECLINED;RSVP=TRUE;X-NUM-GUESTS=2:")
    }));
    assert!(
        lines.contains(&"X-WR-ALARMUID:ALARM-1".to_owned()),
        "the existing alarm is the same one"
    );
    assert!(
        lines.contains(&"TRIGGER;VALUE=DATE-TIME:20260301T080000Z".to_owned()),
        "the mail alarm of another client stays"
    );
    assert!(lines.contains(&"TRIGGER:-PT1H".to_owned()));
}

#[sqlx::test]
async fn all_day_events_are_created_edited_and_read_back(db: PgPool) {
    let setup = setup(db, &series("")).await;
    let calendars = &setup.world.cloud.calendars;
    let mut fields = acloud_core::calendar::EventFields::blank("2026-05-01T00:00:00");
    fields.title = "Feiertag \u{fc}\u{df}".to_owned();
    fields.show_without_time = true;
    fields.duration = "P2D".to_owned();
    let created = calendars
        .create(setup.alice, "personal", &fields, &[])
        .await
        .unwrap()
        .changes
        .remove(0)
        .after
        .unwrap();
    assert!(created.fields.show_without_time);
    assert_eq!(created.fields.duration, "P2D");
    let text = stored(&setup, &format!("{}.ics", created.uid)).await;
    assert!(
        text.contains("DTSTART;VALUE=DATE:20260501") && text.contains("DTEND;VALUE=DATE:20260503")
    );
    let edit = patch(serde_json::json!({ "start": "2026-05-04T00:00:00" }));
    let moved = calendars
        .update(
            setup.alice,
            "personal",
            &created.uid,
            update(Scope::All, None, &edit, 0),
        )
        .await
        .unwrap()
        .changes;
    let after = moved[0].after.as_ref().unwrap();
    assert_eq!(
        (after.fields.start.as_str(), after.fields.duration.as_str()),
        ("2026-05-04T00:00:00", "P2D")
    );
    let timed = patch(
        serde_json::json!({ "showWithoutTime": false, "start": "2026-05-04T10:00:00", "timeZone": "America/New_York", "duration": "PT45M" }),
    );
    let converted = calendars
        .update(
            setup.alice,
            "personal",
            &created.uid,
            update(Scope::All, None, &timed, 1),
        )
        .await
        .unwrap()
        .changes;
    let text = stored(&setup, &format!("{}.ics", created.uid)).await;
    assert!(
        text.contains("DTSTART;TZID=America/New_York:20260504T100000")
            && text.contains("DTEND;TZID=America/New_York:20260504T104500")
    );
    assert!(
        text.contains("BEGIN:VTIMEZONE") && text.contains("TZID:America/New_York"),
        "a new zone brings its definition"
    );
    assert_eq!(
        converted[0].after.as_ref().unwrap().fields.duration,
        "PT45M"
    );
}

#[sqlx::test]
async fn stale_sequences_ranges_and_foreign_access_are_refused(db: PgPool) {
    let setup = setup(db, &series("")).await;
    let calendars = &setup.world.cloud.calendars;
    let edit = patch(serde_json::json!({ "title": "x" }));
    calendars
        .update(
            setup.alice,
            "personal",
            "series-1",
            update(Scope::All, None, &edit, 0),
        )
        .await
        .unwrap();
    assert!(matches!(
        calendars
            .update(
                setup.alice,
                "personal",
                "series-1",
                update(Scope::All, None, &edit, 0)
            )
            .await,
        Err(Error::Changed)
    ));
    assert!(matches!(
        calendars
            .delete(
                setup.alice,
                "personal",
                "series-1",
                Scope::All,
                None,
                Some(0)
            )
            .await,
        Err(Error::Changed)
    ));
    assert!(matches!(
        calendars
            .range(setup.alice, 0, 500 * 86_400 * 1000, None)
            .await,
        Err(Error::Invalid { .. })
    ));
    assert!(matches!(
        calendars.range(setup.alice, 10, 5, None).await,
        Err(Error::Invalid { .. })
    ));
    let mallory = user(&setup.world, "mallory").await;
    assert!(matches!(
        calendars
            .update(
                mallory,
                "personal",
                "series-1",
                update(Scope::All, None, &edit, 1)
            )
            .await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        calendars
            .delete(mallory, "personal", "series-1", Scope::All, None, None)
            .await,
        Err(Error::NotFound)
    ));
    let broken = patch(serde_json::json!({ "start": "tomorrow" }));
    assert!(matches!(
        calendars
            .update(
                setup.alice,
                "personal",
                "series-1",
                update(Scope::All, None, &broken, 1)
            )
            .await,
        Err(Error::Invalid { .. })
    ));
    assert!(acloud_ical::parse(&stored(&setup, "series-1.ics").await).is_ok());
}
